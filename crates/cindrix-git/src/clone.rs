use crate::error::{GitError, Result};
use crate::exec::{Call, GitRunner};
use crate::repo::Repo;
use crate::validate::*;
use std::path::Path;

fn ensure_empty_or_new(dest: &Path) -> Result<()> {
    if !dest.is_absolute() { return Err(GitError::Invalid("destination must be an absolute path".into())); }
    if dest.exists() {
        if !dest.is_dir() { return Err(GitError::DestinationNotEmpty(dest.display().to_string())); }
        if std::fs::read_dir(dest)?.next().is_some() { return Err(GitError::DestinationNotEmpty(dest.display().to_string())); }
    }
    Ok(())
}

impl Repo {
    /// Clone into an empty (or not-yet-existing) directory. Never overwrites. Cloned `origin` has credentials stripped.
    pub fn clone_from(git: &GitRunner, url: &str, dest: &Path) -> Result<Repo> {
        validate_remote_url(url)?;
        ensure_empty_or_new(dest)?;
        let existed = dest.exists();
        let d = dest.to_string_lossy().to_string();
        let o = git.run(Call::new(["clone", "--", url, &d]).locks())?;
        if !o.ok() {
            if !existed { let _ = std::fs::remove_dir_all(dest); }
            return Err(crate::repo::classify_failure(o.code, &o.stderr, &o.out()));
        }
        Repo::open(git, dest)
    }

    /// Initialize a repository in an existing, empty-of-`.git` folder. Refuses if already a repository.
    pub fn init(git: &GitRunner, dir: &Path, initial_branch: &str) -> Result<Repo> {
        validate_ref_name(initial_branch)?;
        if !dir.is_absolute() { return Err(GitError::Invalid("path must be absolute".into())); }
        std::fs::create_dir_all(dir)?;
        if dir.join(".git").exists() { return Err(GitError::Invalid("a Git repository already exists here".into())); }
        let o = git.run(Call::new(["init", "--initial-branch", initial_branch]).dir(dir).locks())?;
        crate::repo::classify(o)?;
        Repo::open(git, dir)
    }
}
