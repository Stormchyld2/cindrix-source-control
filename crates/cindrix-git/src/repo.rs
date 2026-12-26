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

pub(crate) fn classify_failure(code: i32, stderr: &str, stdout: &str) -> GitError {
    let s = format!("{stderr}\n{stdout}");
    let l = s.to_ascii_lowercase();
    let msg = stderr.trim().to_string();
    if l.contains("please tell me who you are") || l.contains("unable to auto-detect email") || l.contains("empty ident name") {
        GitError::IdentityMissing
    } else if l.contains("hook") && (l.contains("declined") || l.contains("exit code") || l.contains("failed") || l.contains("pre-commit") || l.contains("commit-msg")) && !l.contains("shook") {
        GitError::HookFailed(msg)
    } else if l.contains("authentication failed") || l.contains("could not read username") || l.contains("could not read password")
        || l.contains("terminal prompts disabled") || l.contains("permission denied (publickey") || l.contains("invalid username or password")
        || l.contains("403") && l.contains("denied") {
        GitError::AuthFailed(msg)
    } else if l.contains("could not resolve host") || l.contains("failed to connect") || l.contains("connection timed out")
        || l.contains("unable to access") || l.contains("network is unreachable") || l.contains("connection refused") {
        GitError::Network(msg)
    } else if l.contains("[rejected]") || l.contains("non-fast-forward") || l.contains("fetch first") || l.contains("failed to push some refs") {
        GitError::PushRejected(msg)
    } else if l.contains("would be overwritten") || l.contains("please commit your changes or stash") || l.contains("local changes to the following") {
        GitError::DirtyWorkingTree(msg)
    } else {
        GitError::Failed { code, message: msg }
    }
}
