use crate::args::Args;
use crate::error::ApiError;
use crate::service::{Res, Service, TOKEN_ACCOUNT};
use crate::summary::{parse_github_slug, summarize};
use cindrix_credentials::Secret;
use cindrix_git::{CancelToken, Repo};
use cindrix_store::{GithubAccount, RemoteRepoMeta, RepoMapping};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn now_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn now_iso() -> String { format!("unix:{}", now_secs()) }
fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!("m{:x}{:x}", now_secs(), N.fetch_add(1, Ordering::Relaxed) + std::process::id() as u64 * 1000)
}

impl Service {
    /// Read-only view of a repository on GitHub (never cloned, never written). Folders list their entries; text files return their
    /// content up to a size limit; larger or binary files return only their details and a link.
    fn remote_contents(&self, a: &Args) -> Res {
        use base64::Engine;
        const MAX: u64 = 1024 * 1024;
        let (o, n) = (a.s("owner")?, a.s("name")?); let git_ref = a.s("ref")?; let path = a.os("path").unwrap_or_default();
        let v = self.gh()?.contents(&o, &n, &git_ref, &path)?;
        if let Some(arr) = v.as_array() {
            let mut es: Vec<Value> = arr.iter().map(|e| json!({ "name": e["name"], "path": e["path"], "type": e["type"], "size": e["size"] })).collect();
            es.sort_by(|x, y| (x["type"] != "dir").cmp(&(y["type"] != "dir")).then_with(|| x["name"].as_str().unwrap_or("").to_lowercase().cmp(&y["name"].as_str().unwrap_or("").to_lowercase())));
            return Ok(json!({ "kind": "dir", "path": path, "entries": es }));
        }
        let size = v["size"].as_u64().unwrap_or(0); let html = v["html_url"].clone(); let name = v["name"].clone();
        if v["type"] != "file" { return Ok(json!({ "kind": "other", "type": v["type"], "name": name, "html_url": html, "note": "This item is a link or submodule; open it on GitHub." })); }
        if size > MAX || v["content"].as_str().map(|c| c.is_empty()).unwrap_or(true) { return Ok(json!({ "kind": "file", "name": name, "path": path, "size": size, "too_large": true, "html_url": html, "note": format!("This file is {:.1} MB; files over 1 MB are not shown here. Open it on GitHub.", size as f64 / 1048576.0) })); }
        let raw: String = v["content"].as_str().unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = base64::engine::general_purpose::STANDARD.decode(raw).map_err(|_| ApiError::invalid("GitHub returned content that could not be decoded."))?;
        if bytes[..bytes.len().min(8192)].contains(&0) { return Ok(json!({ "kind": "file", "name": name, "path": path, "size": size, "binary": true, "html_url": html })); }
        Ok(json!({ "kind": "file", "name": name, "path": path, "size": size, "text": String::from_utf8_lossy(&bytes), "html_url": html }))
    }

    pub(crate) fn app_op(&self, op: &str, a: &Args, c: CancelToken) -> Res {
        match op {
            "app.info" => {
                let (s, warn) = self.settings()?;
                Ok(json!({ "version": self.cfg.app_version, "git": self.git_info(&s), "credential_backend": self.cfg.creds.backend(),
                    "credentials_secure": self.cfg.creds.is_secure(), "settings_path": self.store.path().display().to_string(), "settings_warning": warn,
                    "os": std::env::consts::OS, "arch": std::env::consts::ARCH }))
            }
            "app.check_path" => {
                let p = PathBuf::from(a.s("path")?);
                if !p.is_absolute() { return Ok(json!({ "valid": false, "reason": "Enter a full path such as D:\\Cindrix\\Project." })); }
                let exists = p.exists();
                let is_dir = p.is_dir();
                let empty = is_dir && std::fs::read_dir(&p).map(|mut d| d.next().is_none()).unwrap_or(false);
                let git = self.runner(c)?;
                let is_repo = is_dir && Repo::open(&git, &p).is_ok();
                let parent_ok = exists || p.parent().map(|x| x.is_dir()).unwrap_or(false);
                Ok(json!({ "valid": true, "exists": exists, "is_dir": is_dir, "empty": empty, "is_repo": is_repo, "parent_exists": parent_ok }))
            }
            "settings.get" => { let (s, w) = self.settings()?; Ok(json!({ "settings": s, "warning": w })) }
            "settings.update" => {
                let patch = a.raw("preferences").cloned().ok_or_else(|| ApiError::invalid("missing preferences"))?;
                self.update_settings(|s| {
                    let mut cur = serde_json::to_value(&s.preferences).unwrap();
                    if let (Some(c), Some(p)) = (cur.as_object_mut(), patch.as_object()) { for (k, v) in p { if c.contains_key(k) { c.insert(k.clone(), v.clone()); } } }
                    s.preferences = serde_json::from_value(cur).map_err(|e| cindrix_store::StoreError::Invalid(e.to_string()))?;
                    s.preferences.editor = std::mem::take(&mut s.preferences.editor).sanitized();
                    Ok(())
                })?;
                Ok(json!(self.settings()?.0.preferences))
            }
            "git.info" => { let (s, _) = self.settings()?; Ok(self.git_info(&s)) }
            "git.test_transport" => {
                let repo = self.open_repo(a, c, true)?;
                let remote = a.os("remote").unwrap_or_else(|| "origin".into());
                let n = repo.ls_remote(&remote)?;
                Ok(json!({ "ok": true, "heads": n, "remote": remote, "auth": if repo.git.auth.is_some() { "app token (askpass)" } else { "git credential helper / SSH" } }))
            }
            "github.status" => self.github_status(),
            "github.connect" => {
                let token = a.s("token")?;
                let client = match &self.cfg.github_base { Some((x, y)) => cindrix_github::Client::with_base(x, y, Some(Secret::new(token.clone()))), None => cindrix_github::Client::new(Some(Secret::new(token.clone()))) };
                let id = client.identity()?;
                if !self.cfg.creds.is_secure() && self.cfg.github_base.is_none() {
                    return Err(ApiError::new("credentials", "Secure credential storage is unavailable on this system, so the token was not saved."));
                }
                self.cfg.creds.set(TOKEN_ACCOUNT, &Secret::new(token))?;
                let acct = GithubAccount { login: id.user.login.clone(), name: id.user.name.clone(), avatar_url: id.user.avatar_url.clone(), scopes: id.scopes.clone(), connected_at: now_iso() };
                self.update_settings(|s| { s.github = Some(acct); Ok(()) })?;
                self.github_status()
            }
            "github.disconnect" => {
                self.cfg.creds.delete(TOKEN_ACCOUNT)?;
                self.update_settings(|s| { s.github = None; Ok(()) })?;
                Ok(json!({ "connected": false, "note": "Disconnected. Local repositories and files were not changed." }))
            }
            "remote_repos.list" => self.list_remote_repos(a.b("refresh")),
            "remote_repos.contents" => self.remote_contents(&a),
            "remote_repos.branches" => { let gh = self.gh()?; Ok(json!(gh.list_branches(&a.s("owner")?, &a.s("name")?)?)) }
            "mapping.list" => self.mapping_list(c),
            "mapping.open_local" => {
                let git = self.runner(c)?;
                let repo = Repo::open(&git, Path::new(&a.s("path")?))?;
                self.add_mapping_for(&repo, a.os("display_name"))
            }
            "mapping.init" => {
                let git = self.runner(c)?;
                let (s, _) = self.settings()?;
                let branch = a.os("branch").unwrap_or(s.preferences.default_branch_name);
                let repo = Repo::init(&git, Path::new(&a.s("path")?), &branch)?;
                self.add_mapping_for(&repo, a.os("display_name"))
            }
            "mapping.clone" => {
                let dest = PathBuf::from(a.s("dest")?);
                let url = match (a.os("url"), a.os("full_name")) {
                    (Some(u), _) => u,
                    (None, Some(f)) => { let (o, n) = f.split_once('/').ok_or_else(|| ApiError::invalid("full_name must be owner/name"))?; format!("https://github.com/{o}/{n}.git") }
                    _ => return Err(ApiError::invalid("provide url or full_name")),
                };
                let git = self.runner(c)?.with_auth(self.transport_auth(Some(&url))?);
                let repo = Repo::clone_from(&git, &url, &dest)?;
                self.add_mapping_for(&repo, a.os("display_name"))
            }
            "mapping.create_remote" => {
                // Create a (private by default) GitHub repository; if a local folder is supplied, init it if needed and
                // add `origin`. Never pushes: publication is a separate explicit action.
                let gh = self.gh()?;
                let private = a.raw("private").and_then(|v| v.as_bool()).unwrap_or(true);
                let name = a.s("name")?;
                let created = match (a.os("template_owner"), a.os("template_name")) {
                    (Some(to), Some(tn)) => {
                        let owner = match a.os("org") { Some(o) => o, None => self.settings()?.0.github.ok_or(cindrix_github::GhError::NotConnected)?.login };
                        gh.create_from_template(&to, &tn, &owner, &name, &a.os("description").unwrap_or_default(), private)?
                    }
                    _ => gh.create_repo(a.os("org").as_deref(), &name, &a.os("description").unwrap_or_default(), private)?,
                };
                let mut out = json!({ "repo": created });
                if let Some(p) = a.os("local_path") {
                    let git = self.runner(c)?;
                    let path = PathBuf::from(&p);
                    let repo = if path.join(".git").exists() { Repo::open(&git, &path)? } else { let (s, _) = self.settings()?; Repo::init(&git, &path, &s.preferences.default_branch_name)? };
                    repo.add_remote("origin", &created.clone_url)?;
                    out["mapping"] = self.add_mapping_for(&repo, Some(created.name.clone()))?;
                    out["note"] = json!("Remote created and linked as origin. Nothing was published; use Push when you are ready.");
                }
                self.invalidate_repo_cache();
                Ok(out)
            }
            "repo_mgmt.create" => self.create_repository(c, &a),
            "remote_repos.visibility" => {
                // Live read of the current visibility (the source of truth is GitHub, not the cached list).
                let gh = self.gh()?; let r = gh.get_repo(&a.s("owner")?, &a.s("name")?)?;
                Ok(json!({ "full_name": r.full_name, "private": r.private, "permission_push": r.permission_push, "html_url": r.html_url, "default_branch": r.default_branch }))
            }
            "remote_repos.set_visibility" => {
                if !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "Changing repository visibility needs explicit confirmation.")); }
                let (owner, name, private) = (a.s("owner")?, a.s("name")?, a.raw("private").and_then(|v| v.as_bool()).ok_or_else(|| ApiError::invalid("private (true/false) is required"))?);
                let gh = self.gh()?; let before = gh.get_repo(&owner, &name)?;
                if before.private == private { return Ok(json!({ "changed": false, "private": before.private, "note": "The repository already has that visibility. Nothing was changed." })); }
                let after = gh.set_visibility(&owner, &name, private)?;
                if after.private != private { return Err(ApiError::new("verification_failed", format!("GitHub reports {} is now {}, not the requested {}. Check the repository settings on GitHub.", after.full_name, if after.private { "private" } else { "public" }, if private { "private" } else { "public" }))); }
                self.invalidate_repo_cache();
                Ok(json!({ "changed": true, "private": after.private, "full_name": after.full_name, "verified": true, "note": if private { "The repository is now private. This does not undo anything that was visible while it was public (forks, clones, caches or search results may remain)." } else { "The repository is now public and visible to everyone." } }))
            }
            "mapping.remove" => { let id = a.s("id")?; self.update_settings(|s| s.remove_mapping(&id))?; Ok(json!({ "removed": true, "note": "The mapping was forgotten. Local files were not touched." })) }
            "mapping.update" => {
                let id = a.s("id")?;
                self.update_settings(|s| {
                    let m = s.mappings.iter_mut().find(|m| m.id == id).ok_or(cindrix_store::StoreError::UnknownMapping)?;
                    if let Some(n) = a.os("display_name") { m.display_name = n; }
                    if a.raw("auto_open").is_some() { m.auto_open = a.b("auto_open"); }
                    Ok(())
                })?;
                Ok(json!({ "ok": true }))
            }
            "mapping.set_active" => {
                let id = a.os("id");
                self.update_settings(|s| {
                    if let Some(i) = &id { if let Some(m) = s.mappings.iter_mut().find(|m| &m.id == i) { m.last_opened = Some(now_iso()); } else { return Err(cindrix_store::StoreError::UnknownMapping); } }
                    s.active_mapping = id; Ok(())
                })?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }

    fn git_info(&self, s: &cindrix_store::Settings) -> Value {
        let r = match s.preferences.git_path.as_deref().filter(|p| !p.is_empty()) { Some(p) => Ok(cindrix_git::GitRunner::new(p)), None => cindrix_git::GitRunner::discover() };
        match r.and_then(|r| r.version().map(|v| (r.exe.display().to_string(), v))) {
            Ok((path, version)) => json!({ "installed": true, "version": version, "path": path }),
            Err(e) => json!({ "installed": false, "error": e.to_string(),
                "remediation": "Install Git for Windows from https://git-scm.com/download/win (default options are fine), then choose Refresh. If Git is installed in a custom location, set its path in Settings > Git." }),
        }
    }

    /// Connection state. The credential in secure storage is the source of truth; the saved account record is only
    /// metadata that can be rebuilt. If settings were lost (for example the data folder was deleted) a valid stored
    /// token is recovered and validated here, without asking for the token again. An explicit Disconnect removes the
    /// credential itself, so nothing can be "recovered" after one.
    fn github_status(&self) -> Res {
        let (s, _) = self.settings()?;
        let acct = s.github.clone();
        let token = match self.token() {
            Ok(t) => t,
            Err(e) => return Ok(json!({ "connected": false, "state": "credential_error", "account": acct, "credential_present": null,
                "message": format!("Secure credential storage could not be read: {}. Nothing was changed.", e.message) })),
        };
        if token.is_none() {
            return Ok(match acct {
                Some(a) => json!({ "connected": false, "state": "credential_missing", "account": a, "credential_present": false, "message": "The saved token is missing from secure storage. Reconnect." }),
                None => json!({ "connected": false, "state": "disconnected", "credential_present": false }),
            });
        }
        match self.gh()?.identity() {
            Ok(id) => {
                let recovered = acct.is_none();
                let rebuilt = GithubAccount {
                    login: id.user.login.clone(), name: id.user.name.clone(), avatar_url: id.user.avatar_url.clone(), scopes: id.scopes.clone(),
                    connected_at: acct.as_ref().map(|a| a.connected_at.clone()).unwrap_or_else(now_iso),
                };
                // Metadata is a cache of what GitHub says; failing to save it must not turn a working connection into an error.
                let _ = self.update_settings(|s| { s.github = Some(rebuilt.clone()); Ok(()) });
                Ok(json!({ "connected": true, "state": "connected", "account": rebuilt, "identity": id, "auth_storage": self.cfg.creds.backend(),
                    "credential_present": true, "recovered": recovered, "checked_at": now_secs() }))
            }
            Err(cindrix_github::GhError::Unauthorized) => Ok(json!({ "connected": false, "state": "expired", "account": acct, "credential_present": true,
                "message": "GitHub rejected the saved token (it is expired, revoked or invalid). Reconnect with a new token." })),
            Err(cindrix_github::GhError::Forbidden(m)) => Ok(json!({ "connected": false, "state": "permission_limited", "account": acct, "credential_present": true,
                "message": format!("GitHub accepted the token but denied the request: {m}. Check the token's permissions and any organization approval.") })),
            Err(cindrix_github::GhError::Offline(m)) => Ok(json!({ "connected": false, "state": "offline", "account": acct, "credential_present": true,
                "message": format!("Offline: {m}. A saved token exists and will be checked again when GitHub is reachable.") })),
            Err(cindrix_github::GhError::RateLimited { reset }) => Ok(json!({ "connected": true, "state": "rate_limited", "account": acct, "credential_present": true, "reset": reset })),
            Err(e) => Err(e.into()),
        }
    }

    fn invalidate_repo_cache(&self) { let _ = self.update_settings(|s| { s.repo_cache.fetched_at = None; Ok(()) }); }

    fn list_remote_repos(&self, refresh: bool) -> Res {
        let (s, _) = self.settings()?;
        let mapped: serde_json::Map<String, Value> = s.mappings.iter().filter_map(|m| m.remote_full_name.as_ref().map(|f| (f.to_lowercase(), json!(m.id)))).collect();
        let cached = || json!({ "repos": s.repo_cache.repos, "fetched_at": s.repo_cache.fetched_at, "mapped": mapped, "source": "cached" });
        if !refresh && s.repo_cache.fetched_at.is_some() { let mut v = cached(); v["stale"] = json!(true); return Ok(v); }
        match self.gh().and_then(|g| g.list_repos().map_err(Into::into)) {
            Ok(list) => {
                let metas: Vec<RemoteRepoMeta> = list.iter().map(|r| RemoteRepoMeta { id: r.id, full_name: r.full_name.clone(), owner: r.owner.clone(), name: r.name.clone(), private: r.private, is_template: r.is_template, default_branch: r.default_branch.clone(), html_url: r.html_url.clone(), clone_url: r.clone_url.clone(), description: r.description.clone(), pushed_at: r.pushed_at.clone(), permission_push: r.permission_push }).collect();
                let t = now_secs();
                let m2 = metas.clone();
                self.update_settings(|s| { s.repo_cache.repos = m2; s.repo_cache.fetched_at = Some(t); Ok(()) })?;
                Ok(json!({ "repos": metas, "fetched_at": t, "stale": false, "mapped": mapped, "source": "live" }))
            }
            Err(e) => {
                // Offline, rate limit, expired auth: show cached metadata clearly marked stale with the reason.
                let mut v = cached(); v["stale"] = json!(true); v["error"] = serde_json::to_value(&e).unwrap(); Ok(v)
            }
        }
    }

    fn mapping_list(&self, c: CancelToken) -> Res {
        let (s, _) = self.settings()?;
        let git = match self.runner(c) { Ok(g) => g, Err(e) => return Ok(json!({ "git_missing": true, "error": e, "mappings": s.mappings, "active": s.active_mapping })) };
        let out: Vec<Value> = std::thread::scope(|sc| {
            let hs: Vec<_> = s.mappings.iter().map(|m| { let g = git.clone(); sc.spawn(move || summarize(&g, m)) }).collect();
            hs.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        // Reconcile stored identity with the live remote URL (a clone into a custom folder, a renamed or re-pointed remote).
        let fixes: Vec<(String, Option<String>, Option<String>)> = out.iter().filter_map(|v| {
            let id = v["id"].as_str()?.to_string();
            let live = v["remote_full_name"].as_str().map(|x| x.to_string());
            let stored = s.mappings.iter().find(|m| m.id == id)?.remote_full_name.clone();
            if v["is_repo"].as_bool() != Some(true) { return None; }
            if live.is_some() && live.as_deref().map(|x| x.to_lowercase()) != stored.as_deref().map(|x| x.to_lowercase()) { Some((id, live, v["remote_url"].as_str().map(|x| x.to_string()))) } else { None }
        }).collect();
        if !fixes.is_empty() {
            let _ = self.update_settings(|st| { for (id, full, url) in &fixes { if let Some(m) = st.mappings.iter_mut().find(|m| &m.id == id) { m.remote_full_name = full.clone(); m.remote_url = url.clone(); } } Ok(()) });
        }
        Ok(json!({ "mappings": out, "active": s.active_mapping }))
    }

    fn add_mapping_for(&self, repo: &Repo, name: Option<String>) -> Res {
        let remote = repo.remotes()?.into_iter().find(|r| r.name == "origin");
        let full = remote.as_ref().and_then(|r| parse_github_slug(&r.fetch_url)).map(|(o, n)| format!("{o}/{n}"));
        let display = name.or_else(|| repo.root.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "repository".into());
        let m = RepoMapping { id: new_id(), display_name: display, local_path: repo.root.display().to_string(), remote_full_name: full, remote_url: remote.map(|r| r.fetch_url), auto_open: true, added_at: now_iso(), last_opened: None };
        let m2 = m.clone();
        self.update_settings(|s| { s.add_mapping(m2)?; s.active_mapping = Some(m.id.clone()); Ok(()) })?;
        Ok(json!({ "mapping": m }))
    }

    /// Unified repository creation: local-only, GitHub-only, local + GitHub, or from a template. Nothing is pushed unless
    /// `publish` is true (an explicit choice in the dialog). Verifies what it created before reporting success.
    fn create_repository(&self, c: CancelToken, a: &Args) -> Res {
        let mode = a.s("mode")?; let name = a.s("name")?.trim().to_string();
        if !matches!(mode.as_str(), "local" | "github" | "both" | "template") { return Err(ApiError::invalid("mode must be local, github, both or template")); }
        if name.is_empty() || name.len() > 100 || !name.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-')) || name.starts_with('.') || name.ends_with(".git") { return Err(ApiError::invalid("Use letters, numbers, dots, dashes and underscores only (up to 100 characters).")); }
        let private = a.raw("private").and_then(|v| v.as_bool()).unwrap_or(true);
        let desc = a.os("description").unwrap_or_default();
        let (s, _) = self.settings()?;
        let branch = a.os("branch").filter(|b| !b.trim().is_empty()).unwrap_or(s.preferences.default_branch_name.clone());
        cindrix_git::validate_ref_name(&branch)?;
        let readme = a.b("readme"); let gitignore = a.os("gitignore").filter(|g| !g.is_empty() && g != "none"); let license = a.os("license").filter(|g| !g.is_empty() && g != "none");
        let mut out = json!({ "mode": mode });
        let mut steps: Vec<String> = vec![];
        // 1. remote (github / both / template)
        let mut remote = None;
        if mode != "local" {
            let gh = self.gh()?;
            let created = if mode == "template" {
                let (to, tn) = (a.s("template_owner")?, a.s("template_name")?);
                let owner = match a.os("org") { Some(o) => o, None => s.github.clone().ok_or(cindrix_github::GhError::NotConnected)?.login };
                gh.create_from_template(&to, &tn, &owner, &name, &desc, private)?
            } else {
                // GitHub-only may initialize on GitHub; for "both" the remote stays empty so local history is the only history.
                let init = if mode == "github" { cindrix_github::RepoInit { auto_init: readme || gitignore.is_some() || license.is_some(), gitignore_template: gitignore.clone(), license_template: license.clone() } } else { Default::default() };
                gh.create_repo_with(a.os("org").as_deref(), &name, &desc, private, &init)?
            };
            // verify by reading it back
            let back = gh.get_repo(&created.owner, &created.name)?;
            if back.private != private { return Err(ApiError::new("verification_failed", format!("{} was created but GitHub reports it as {}; you asked for {}. Check it on GitHub before using it.", back.full_name, if back.private { "private" } else { "public" }, if private { "private" } else { "public" }))); }
            steps.push(format!("Created {} on GitHub ({}).", back.full_name, if back.private { "private" } else { "public" }));
            out["repo"] = json!(back); remote = Some(back);
        }
        // 2. local (local / both)
        if matches!(mode.as_str(), "local" | "both") {
            let parent = PathBuf::from(a.s("parent_path")?);
            if !parent.is_dir() { return Err(ApiError::new("folder_missing", format!("The folder {} does not exist. Choose an existing parent folder.", parent.display()))); }
            let dest = parent.join(&name);
            if dest.exists() && std::fs::read_dir(&dest).map(|mut d| d.next().is_some()).unwrap_or(true) { return Err(ApiError::new("destination_not_empty", format!("{} already exists and is not empty. Choose another name or folder; nothing was changed locally.", dest.display()))); }
            std::fs::create_dir_all(&dest).map_err(|e| ApiError::new("io", format!("Could not create {}: {e}", dest.display())))?;
            let git = self.runner(c)?;
            let repo = Repo::init(&git, &dest, &branch)?;
            steps.push(format!("Initialized a local repository with branch {branch} at {}.", repo.root.display()));
            let mut files = vec![];
            if readme { std::fs::write(dest.join("README.md"), format!("# {name}\n\n{desc}\n")).map_err(|e| ApiError::new("io", e.to_string()))?; files.push("README.md"); }
            if let Some(g) = &gitignore { if let Some(t) = builtin_gitignore(g) { std::fs::write(dest.join(".gitignore"), t).map_err(|e| ApiError::new("io", e.to_string()))?; files.push(".gitignore"); } else { steps.push(format!("No built-in .gitignore for {g}; none was written locally.")); } }
            if !files.is_empty() {
                repo.stage_all()?;
                let (n, e) = (Some(s.preferences.git_user_name.clone()).filter(|x| !x.is_empty() && repo.identity().0.is_none()), Some(s.preferences.git_user_email.clone()).filter(|x| !x.is_empty() && repo.identity().1.is_none()));
                match repo.commit(&cindrix_git::CommitOptions { message: "Initial commit".into(), author_name: n, author_email: e }) {
                    Ok(_) => steps.push(format!("Created {} and made the initial commit.", files.join(", "))),
                    Err(cindrix_git::GitError::IdentityMissing) => steps.push(format!("Created {} but did not commit: Git needs your name and email (Settings > Git).", files.join(", "))),
                    Err(e) => return Err(e.into()),
                }
            }
            if let Some(r) = &remote {
                repo.add_remote("origin", &r.clone_url)?;
                steps.push("Linked the GitHub repository as origin. Nothing has been pushed.".into());
            }
            let mapping = self.add_mapping_for(&repo, Some(name.clone()))?;
            // verify mapping + remote
            let remotes = repo.remotes()?;
            if remote.is_some() && !remotes.iter().any(|x| x.name == "origin") { return Err(ApiError::new("verification_failed", "The repository was created but origin is not configured.")); }
            out["mapping"] = mapping; out["local_path"] = json!(repo.root.display().to_string());
            if remote.is_some() && a.b("publish") {
                let has_commit = repo.log(&cindrix_git::LogQuery { limit: 1, ..Default::default() }).map(|l| !l.is_empty()).unwrap_or(false);
                if has_commit {
                    let git2 = self.runner(CancelToken::new())?.with_auth(self.transport_auth(remote.as_ref().map(|r| r.clone_url.as_str()))?);
                    let r2 = Repo::open(&git2, &repo.root)?;
                    match r2.push("origin", &branch, true) { Ok(_) => steps.push(format!("Published {branch} to GitHub (you chose Publish now).")), Err(e) => { steps.push(format!("The repository was created but publishing failed: {e}. Your local commit is safe; use Push to retry.")); out["publish_error"] = json!(ApiError::from(e)); } }
                } else { steps.push("Nothing to publish yet: add a README or make a commit first.".into()); }
            }
        }
        self.invalidate_repo_cache();
        out["steps"] = json!(steps);
        Ok(out)
    }
}

/// Small built-in .gitignore templates for local creation (GitHub-side creation uses GitHub's own templates).
fn builtin_gitignore(name: &str) -> Option<&'static str> {
    match name {
        "Node" => Some("node_modules/\ndist/\n.env\n*.log\n.DS_Store\n"),
        "Rust" => Some("target/\nCargo.lock.bak\n*.pdb\n"),
        "Python" => Some("__pycache__/\n*.py[cod]\n.venv/\nvenv/\n.env\ndist/\n*.egg-info/\n"),
        "Visual Studio" | "VisualStudio" => Some(".vs/\nbin/\nobj/\n*.user\n"),
        "Windows" => Some("Thumbs.db\nDesktop.ini\n$RECYCLE.BIN/\n"),
        _ => None,
    }
}
