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
}

