use crate::args::Args;
use crate::error::ApiError;
use cindrix_credentials::{CredentialStore, Secret};
use cindrix_git::{CancelToken, GitAuth, GitRunner, Repo};
use cindrix_github::Client;
use cindrix_store::{Settings, SettingsStore};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub const TOKEN_ACCOUNT: &str = "github-token";

pub struct ServiceConfig {
    /// Application data directory (settings.json lives here).
    pub data_dir: PathBuf,
    /// Executable Git invokes as GIT_ASKPASS (the app itself, started with `--askpass`).
    pub askpass_exe: PathBuf,
    pub creds: Box<dyn CredentialStore>,
    /// Override GitHub API/upload bases (tests only).
    pub github_base: Option<(String, String)>,
    pub app_version: String,
}

pub struct Service {
    pub(crate) cfg: ServiceConfig,
    pub(crate) store: SettingsStore,
    pub(crate) settings_lock: Mutex<()>,
    pub(crate) ops: Mutex<HashMap<String, CancelToken>>,
    pub(crate) procs: crate::process::ProcManager,
    pub(crate) ptys: crate::pty::PtyManager,
}

pub type Res = Result<Value, ApiError>;

/// Answer a Git askpass prompt from the environment. Called by the host when started with `--askpass <prompt>`.
pub fn askpass_response(prompt: &str) -> Option<String> {
    let p = prompt.to_ascii_lowercase();
    if p.starts_with("username") { std::env::var("CINDRIX_ASKPASS_USER").ok() }
    else if p.starts_with("password") { std::env::var("CINDRIX_ASKPASS_SECRET").ok() }
    else { None }
}

impl Service {
    pub fn new(cfg: ServiceConfig) -> Self {
        let store = SettingsStore::new(&cfg.data_dir);
        Service { cfg, store, settings_lock: Mutex::new(()), ops: Mutex::new(HashMap::new()), procs: Default::default(), ptys: Default::default() }
    }

    /// Stop every process this application started (called on exit).
    pub fn shutdown(&self) { self.procs.kill_all(); self.ptys.kill_all(); }

    pub fn cancel(&self, op_id: &str) { if let Some(t) = self.ops.lock().unwrap().get(op_id) { t.cancel(); } }

    pub fn settings(&self) -> Result<(Settings, Option<String>), ApiError> {
        let l = self.store.load()?;
        Ok((l.value, l.warning))
    }
    pub(crate) fn update_settings<R>(&self, f: impl FnOnce(&mut Settings) -> cindrix_store::Result<R>) -> Result<R, ApiError> {
        let _g = self.settings_lock.lock().unwrap_or_else(|e| e.into_inner());
        Ok(self.store.update(f)?)
    }

    pub(crate) fn runner(&self, cancel: CancelToken) -> Result<GitRunner, ApiError> {
        let (s, _) = self.settings()?;
        let r = match s.preferences.git_path.as_deref().filter(|p| !p.is_empty()) { Some(p) => GitRunner::new(p), None => GitRunner::discover()? };
        Ok(r.with_cancel(cancel))
    }

    pub(crate) fn token(&self) -> Result<Option<Secret>, ApiError> { Ok(self.cfg.creds.get(TOKEN_ACCOUNT)?) }

    pub(crate) fn gh(&self) -> Result<Client, ApiError> {
        let t = self.token()?.ok_or(cindrix_github::GhError::NotConnected)?;
        Ok(match &self.cfg.github_base { Some((a, u)) => Client::with_base(a, u, Some(t)), None => Client::new(Some(t)) })
    }

    /// Git auth for network operations: only when the user chose app-token transport, a token exists, and
    /// the target is github.com over HTTPS. Never used for local-only operations.
    pub(crate) fn transport_auth(&self, url: Option<&str>) -> Result<Option<GitAuth>, ApiError> {
        let (s, _) = self.settings()?;
        if s.preferences.git_transport != "app-token" { return Ok(None); }
        if let Some(u) = url { if !u.starts_with("https://github.com/") && self.cfg.github_base.is_none() { return Ok(None); } }
        let (Some(t), Some(acct)) = (self.token()?, s.github.as_ref()) else { return Ok(None) };
        Ok(Some(GitAuth { username: acct.login.clone(), secret: t.expose().to_string(), askpass_exe: self.cfg.askpass_exe.clone() }))
    }

    /// Resolve the local path from `repo` (mapping id) or `path`.
    pub(crate) fn resolve_path(&self, a: &Args) -> Result<PathBuf, ApiError> {
        if let Some(id) = a.os("repo") {
            let (s, _) = self.settings()?;
            let m = s.mappings.iter().find(|m| m.id == id).ok_or_else(|| ApiError::new("unknown_repository", "That repository is not in your list."))?;
            let p = PathBuf::from(&m.local_path);
            if !p.is_dir() { return Err(ApiError::new("folder_missing", format!("The folder {} no longer exists. Reconnect it or remove the mapping.", m.local_path))); }
            return Ok(p);
        }
        Ok(PathBuf::from(a.s("path")?))
    }

    pub(crate) fn open_repo(&self, a: &Args, cancel: CancelToken, network: bool) -> Result<Repo, ApiError> {
        let path = self.resolve_path(a)?;
        let mut git = self.runner(cancel)?;
        let repo = Repo::open(&git, &path)?;
        if network {
            let url = repo.remotes()?.into_iter().find(|r| r.name == "origin").map(|r| r.fetch_url);
            git = git.with_auth(self.transport_auth(url.as_deref())?);
            return Ok(repo.with_runner(git));
        }
        Ok(repo)
    }

    /// Run one operation. `op_id` (optional) lets the host cancel it with [`Service::cancel`].
    pub fn call(&self, op: &str, args: Value, op_id: Option<&str>) -> Res {
        let cancel = CancelToken::new();
        if let Some(id) = op_id { self.ops.lock().unwrap().insert(id.to_string(), cancel.clone()); }
        let a = Args(args);
        let r = self.dispatch(op, &a, cancel);
        if let Some(id) = op_id { self.ops.lock().unwrap().remove(id); }
        r
    }

    fn dispatch(&self, op: &str, a: &Args, c: CancelToken) -> Res {
        let (ns, _) = op.split_once('.').unwrap_or((op, ""));
        match ns {
            "app" | "settings" | "git" | "github" | "mapping" | "remote_repos" | "repo_mgmt" => self.app_op(op, a, c),
            "repo" => self.repo_op(op, a, c),
            "actions" | "releases" => self.actions_op(op, a, c),
            "fs" => self.fs_op(op, a, c),
            "extensions" => self.extensions_op(op, a),
            "proc" => self.proc_op(op, a, c),
            "pty" => self.pty_op(op, a),
            "env" | "tasks" => self.dev_op(op, a, c),
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }
}
