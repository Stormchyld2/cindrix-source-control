use crate::error::{GitError, Result};
use crate::exec::{Call, GitRunner, Output};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

fn locks() -> &'static Mutex<HashMap<PathBuf, Arc<Mutex<()>>>> {
    static L: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// A validated local repository. Mutations take the per-repository lock so conflicting operations serialize.
#[derive(Clone)]
pub struct Repo {
    pub root: PathBuf,
    pub git: GitRunner,
    lock: Arc<Mutex<()>>,
}

impl Repo {
    /// Open an existing working tree. `path` may be any directory inside the repository; the top level is resolved.
    pub fn open(git: &GitRunner, path: &Path) -> Result<Repo> {
        if !path.is_absolute() {
            return Err(GitError::Invalid("repository path must be absolute".into()));
        }
        if !path.is_dir() {
            return Err(GitError::NotARepository(path.display().to_string()));
        }
        let o = git.run(Call::new(["rev-parse", "--show-toplevel"]).dir(path))?;
        if !o.ok() {
            return Err(GitError::NotARepository(path.display().to_string()));
        }
        let top = PathBuf::from(o.out().trim());
        let root = crate::validate::simplify_path(&std::fs::canonicalize(&top).unwrap_or(top));
        Ok(Self::from_root(git, root))
    }
    pub(crate) fn from_root(git: &GitRunner, root: PathBuf) -> Repo {
        let key = root.clone();
        let lock = locks().lock().unwrap().entry(key).or_default().clone();
        Repo { root, git: git.clone(), lock }
    }
    pub fn with_runner(&self, git: GitRunner) -> Repo { Repo { git, ..self.clone() } }

    /// Read-only invocation (no index lock taken: `GIT_OPTIONAL_LOCKS=0`).
    pub fn read(&self, args: &[&str]) -> Result<Output> {
        self.git.run(Call::new(args.iter().copied()).dir(&self.root))
    }
    pub fn read_ok(&self, args: &[&str]) -> Result<Output> {
        let o = self.read(args)?;
        classify(o)
    }
    /// Mutating invocation, serialized per repository.
    pub fn write(&self, args: &[&str]) -> Result<Output> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let o = self.git.run(Call::new(args.iter().copied()).dir(&self.root).locks())?;
        classify(o)
    }
    pub fn write_stdin(&self, args: &[&str], stdin: &[u8]) -> Result<Output> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let o = self.git.run(Call::new(args.iter().copied()).dir(&self.root).stdin(stdin).locks())?;
        classify(o)
    }
    /// Like `write` but returns the raw output so callers can interpret non-zero exits (merge conflicts).
    pub fn write_raw(&self, args: &[&str]) -> Result<Output> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.git.run(Call::new(args.iter().copied()).dir(&self.root).locks())
    }
    /// Absolute path of a validated repository-relative path.
    pub fn abs(&self, rel: &str) -> Result<PathBuf> {
        crate::validate::validate_rel_path(rel)?;
        let p = self.root.join(rel);
        // Reject symlink escapes for existing parents.
        if let Some(parent) = p.parent() {
            if let Ok(c) = std::fs::canonicalize(parent).map(|c| crate::validate::simplify_path(&c)) {
                if !c.starts_with(&self.root) {
                    return Err(GitError::Invalid(format!("path resolves outside the repository: {rel}")));
                }
            }
        }
        Ok(p)
    }
    pub fn git_dir(&self) -> Result<PathBuf> {
        let o = self.read_ok(&["rev-parse", "--absolute-git-dir"])?;
        Ok(PathBuf::from(o.out().trim()))
    }
    pub fn has_commits(&self) -> bool {
        self.read(&["rev-parse", "--verify", "-q", "HEAD"]).map(|o| o.ok()).unwrap_or(false)
    }
}

/// Map failed git output to a typed error.
pub fn classify(o: Output) -> Result<Output> {
    if o.ok() {
        return Ok(o);
    }
    Err(classify_failure(o.code, &o.stderr, &o.out()))
}

/// HTTP status that Git reports for a failed HTTPS request ("The requested URL returned error: 403").
fn http_status(l: &str) -> Option<u16> {
    let i = l.find("returned error: ")?; l[i + 16..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

pub(crate) fn classify_failure(code: i32, stderr: &str, stdout: &str) -> GitError {
    let s = format!("{stderr}\n{stdout}");
    let l = s.to_ascii_lowercase();
    let msg = stderr.trim().to_string();
    let remote_side = l.contains("remote:") || l.contains("[remote rejected]");
    let status = http_status(&l);
    if l.contains("please tell me who you are") || l.contains("unable to auto-detect email") || l.contains("empty ident name") {
        return GitError::IdentityMissing;
    }
    // Remote policy first: these also contain words like "hook" or "denied" that must not be misread.
    if l.contains("protected branch") || l.contains("gh006") || l.contains("required status check") || l.contains("cannot update this protected ref")
        || l.contains("changes must be made through a pull request") || l.contains("gh013") || l.contains("repository rule violations") {
        return GitError::BranchProtected(msg);
    }
    if l.contains("saml") && (l.contains("sso") || l.contains("enforcement")) { return GitError::RepoAccess(msg); }
    if status == Some(401) || l.contains("authentication failed") || l.contains("could not read username") || l.contains("could not read password")
        || l.contains("terminal prompts disabled") || l.contains("permission denied (publickey") || l.contains("invalid username or password") || l.contains("bad credentials") {
        return GitError::AuthFailed(msg);
    }
    if status == Some(403) || l.contains("write access to repository not granted") || l.contains("resource not accessible by")
        || (l.contains("permission to ") && l.contains(" denied to ")) || l.contains("insufficient permission") {
        return GitError::InsufficientPermissions(msg);
    }
    if status == Some(404) || l.contains("repository not found") || l.contains("does not appear to be a git repository") || l.contains("could not read from remote repository") && !l.contains("fatal: unable to access") {
        return GitError::RepoAccess(msg);
    }
    if l.contains("could not resolve host") || l.contains("network is unreachable") || l.contains("no route to host") || l.contains("temporary failure in name resolution") {
        return GitError::Offline(msg);
    }
    if status.is_none() && (l.contains("failed to connect") || l.contains("connection timed out") || l.contains("connection refused") || l.contains("connection reset")
        || l.contains("unable to access") || l.contains("ssl") || l.contains("operation timed out") || l.contains("early eof")) {
        return GitError::Network(msg);
    }
    if l.contains("non-fast-forward") || l.contains("fetch first") || (l.contains("[rejected]") && (l.contains("stale info") || l.contains("(fetch first)") || l.contains("already exists"))) {
        return GitError::PushRejected(msg);
    }
    if remote_side && (l.contains("[remote rejected]") || l.contains("declined") || l.contains("rejected")) { return GitError::RemoteRejected(msg); }
    if l.contains("[rejected]") || l.contains("failed to push some refs") { return GitError::PushRejected(msg); }
    if l.contains("hook") && !remote_side && (l.contains("declined") || l.contains("exit code") || l.contains("failed") || l.contains("pre-commit") || l.contains("commit-msg")) && !l.contains("shook") {
        return GitError::HookFailed(msg);
    }
    if l.contains("would be overwritten") || l.contains("please commit your changes or stash") || l.contains("local changes to the following") {
        return GitError::DirtyWorkingTree(msg);
    }
    GitError::Failed { code, message: msg }
}

#[cfg(test)]
mod classify_tests {
    use super::*;
    fn k(stderr: &str) -> String {
        let d = format!("{:?}", classify_failure(1, stderr, ""));
        let name: String = d.chars().take_while(|c| c.is_alphanumeric()).collect();
        let mut out = String::new(); for (i, c) in name.chars().enumerate() { if c.is_uppercase() && i > 0 { out.push('_'); } out.push(c.to_ascii_lowercase()); } out
    }
    #[test]
    fn fine_grained_token_without_write_is_a_permission_error_not_a_network_error() {
        let e = "remote: Write access to repository not granted.\nfatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 403";
        assert_eq!(k(e), "insufficient_permissions");
        assert_eq!(k("remote: Permission to o/r.git denied to someone.\nfatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 403"), "insufficient_permissions");
    }
    #[test]
    fn distinguishes_auth_access_offline_network_protection_and_rejections() {
        assert_eq!(k("remote: Invalid username or password.\nfatal: Authentication failed for 'https://github.com/o/r.git/'"), "auth_failed");
        assert_eq!(k("fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 401"), "auth_failed");
        assert_eq!(k("remote: Repository not found.\nfatal: repository 'https://github.com/o/r.git/' not found"), "repo_access");
        assert_eq!(k("fatal: unable to access 'https://github.com/o/r.git/': The requested URL returned error: 404"), "repo_access");
        assert_eq!(k("fatal: unable to access 'https://github.com/o/r.git/': Could not resolve host: github.com"), "offline");
        assert_eq!(k("fatal: unable to access 'https://github.com/o/r.git/': Failed to connect to github.com port 443 after 21000 ms: Timed out"), "network");
        assert_eq!(k("remote: error: GH006: Protected branch update failed for refs/heads/main.\nremote: error: Changes must be made through a pull request.\n ! [remote rejected] main -> main (protected branch hook declined)"), "branch_protected");
        assert_eq!(k(" ! [rejected]        main -> main (non-fast-forward)\nerror: failed to push some refs to 'https://github.com/o/r.git'"), "push_rejected");
        assert_eq!(k(" ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs"), "push_rejected");
        assert_eq!(k("remote: error: GH013: Repository rule violations found for refs/heads/main.\n ! [remote rejected] main -> main (push declined due to repository rule violations)"), "branch_protected");
        assert_eq!(k("remote: some custom server message\n ! [remote rejected] main -> main (pre-receive hook declined)"), "remote_rejected");
        assert_eq!(k("remote: Organization SAML enforcement: authorize this token for SSO"), "repo_access");
    }
    #[test]
    fn local_hooks_and_other_errors_keep_their_classes() {
        assert_eq!(k("husky - pre-commit hook exited with code 1 (error)"), "hook_failed");
        assert_eq!(k("fatal: something unexpected"), "failed");
    }
    #[test]
    fn redacted_output_stays_redacted_through_classification() {
        let red = crate::exec::redact("fatal: unable to access 'https://user:ghp_0123456789abcdef0123456789abcdef0123@github.com/o/r.git/': The requested URL returned error: 403");
        let e = classify_failure(1, &red, "");
        assert!(!format!("{e:?} {e}").contains("ghp_0123456789"));
        assert_eq!(k(&red), "insufficient_permissions");
    }
}
