use crate::error::{GitError, Result};
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PullStrategy { FastForwardOnly, Merge, Rebase }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncReport { pub fetched: bool, pub pulled: bool, pub pushed: bool, pub message: String }

impl Repo {
    /// Read-only reachability/authentication probe of a remote (`git ls-remote --heads`).
    pub fn ls_remote(&self, remote: &str) -> Result<usize> {
        validate_remote_name(remote)?;
        let o = self.read_ok(&["ls-remote", "--heads", remote])?;
        Ok(o.out().lines().count())
    }

    pub fn fetch(&self, remote: Option<&str>, prune: bool) -> Result<String> {
        let r = remote.unwrap_or("--all");
        if remote.is_some() { validate_remote_name(r)?; }
        let mut a = vec!["fetch", "--tags"];
        if prune { a.push("--prune"); }
        a.push(r);
        let o = self.write(&a)?;
        Ok(format!("{}{}", o.stderr, o.out()).trim().to_string())
    }

    /// Integrate the upstream into the current branch using an explicit strategy.
    pub fn pull(&self, strategy: PullStrategy) -> Result<String> {
        let st = self.status()?;
        if st.upstream.is_none() { return Err(GitError::Invalid("the current branch has no upstream; set one first".into())); }
        if st.detached { return Err(GitError::Invalid("detached HEAD: switch to a branch first".into())); }
        let flag = match strategy { PullStrategy::FastForwardOnly => "--ff-only", PullStrategy::Merge => "--no-rebase", PullStrategy::Rebase => "--rebase" };
        let o = self.write_raw(&["pull", flag, "--no-edit"])?;
        if o.ok() { return Ok(format!("{}{}", o.out(), o.stderr).trim().to_string()); }
        let st = self.status()?;
        let conf: Vec<String> = st.changes.iter().filter(|c| c.conflicted).map(|c| c.path.clone()).collect();
        if !conf.is_empty() { return Err(GitError::Conflicts(conf)); }
        let l = o.stderr.to_ascii_lowercase();
        if l.contains("not possible to fast-forward") || l.contains("diverging") || l.contains("cannot fast-forward") {
            return Err(GitError::Failed { code: o.code, message: "Branches have diverged; choose Merge or Rebase to integrate.".into() });
        }
        Err(crate::repo::classify(o).unwrap_err())
    }

    /// Publish `branch` to `remote`. Never forces. Only runs on explicit user action.
    pub fn push(&self, remote: &str, branch: &str, set_upstream: bool) -> Result<String> {
        validate_remote_name(remote)?; validate_ref_name(branch)?;
        let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
        let mut a = vec!["push", "--porcelain"];
        if set_upstream { a.push("-u"); }
        a.extend([remote, &spec]);
        let o = self.write(&a)?;
        Ok(format!("{}{}", o.out(), o.stderr).trim().to_string())
    }

    /// Explicit sync: fetch, integrate when behind, push when ahead. Stops at the first failure or conflict.
    pub fn sync(&self, remote: &str, strategy: PullStrategy) -> Result<SyncReport> {
        let st0 = self.status()?;
        let branch = st0.branch.clone().ok_or_else(|| GitError::Invalid("detached HEAD".into()))?;
        self.fetch(Some(remote), false)?;
        let st = self.status()?;
        let mut rep = SyncReport { fetched: true, pulled: false, pushed: false, message: String::new() };
        if st.upstream.is_none() || st.upstream_gone {
            self.push(remote, &branch, true)?;
            rep.pushed = true;
            rep.message = format!("Published {branch} and set upstream.");
            return Ok(rep);
        }
        if st.behind > 0 {
            self.pull(strategy)?;
            rep.pulled = true;
        }
        let st = self.status()?;
        if st.ahead > 0 {
            self.push(remote, &branch, false)?;
            rep.pushed = true;
        }
        rep.message = "Synchronized.".into();
        Ok(rep)
    }
}
