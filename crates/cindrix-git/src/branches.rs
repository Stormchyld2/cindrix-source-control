use crate::error::{GitError, Result};
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub sha: String,
    pub subject: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MergeOutcome { pub fast_forward: bool, pub already_up_to_date: bool, pub message: String }

fn parse_track(t: &str) -> (u32, u32) {
    let (mut a, mut b) = (0, 0);
    for part in t.trim_matches(|c| c == '[' || c == ']').split(',') {
        let p = part.trim();
        if let Some(n) = p.strip_prefix("ahead ") { a = n.parse().unwrap_or(0) }
        if let Some(n) = p.strip_prefix("behind ") { b = n.parse().unwrap_or(0) }
    }
    (a, b)
}

impl Repo {
    pub fn branches(&self) -> Result<Vec<Branch>> {
        let fmt = "%(refname)%1f%(refname:short)%1f%(HEAD)%1f%(upstream:short)%1f%(upstream:track)%1f%(objectname:short)%1f%(contents:subject)";
        let o = self.read_ok(&["for-each-ref", "--format", fmt, "refs/heads", "refs/remotes"])?;
        let default = self.default_branch();
        let mut v = vec![];
        for line in o.out().lines() {
            let f: Vec<&str> = line.split('\x1f').collect();
            if f.len() < 7 { continue; }
            let remote = f[0].starts_with("refs/remotes/");
            if remote && f[0].ends_with("/HEAD") { continue; }
            let (a, b) = parse_track(f[4]);
            let name = f[1].to_string();
            let short_default = name.rsplit('/').next().unwrap_or("");
            v.push(Branch {
                is_default: default.as_deref() == Some(if remote { short_default } else { name.as_str() }),
                name, remote, current: f[2] == "*", upstream: if f[3].is_empty() { None } else { Some(f[3].into()) },
                ahead: a, behind: b, sha: f[5].into(), subject: f[6].into(),
            });
        }
        Ok(v)
    }

    /// Default branch from `origin/HEAD` if known, else `init.defaultBranch`/`main`/`master` presence.
    pub fn default_branch(&self) -> Option<String> {
        if let Ok(o) = self.read(&["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"]) {
            if o.ok() { return o.out().trim().strip_prefix("origin/").map(|s| s.to_string()); }
        }
        for c in ["main", "master"] {
            if self.read(&["show-ref", "--verify", "-q", &format!("refs/heads/{c}")]).map(|o| o.ok()).unwrap_or(false) { return Some(c.into()); }
        }
        None
    }

    pub fn create_branch(&self, name: &str, start: Option<&str>, switch: bool) -> Result<()> {
        validate_ref_name(name)?;
        let mut a = vec!["branch", name];
        if let Some(s) = start { validate_rev(s)?; a.push(s); }
        self.write(&a)?;
        if switch { self.switch_branch(name)?; }
        Ok(())
    }

    /// Switch branches. Git itself refuses when local edits would be overwritten; we surface that as
    /// `DirtyWorkingTree` and never stash or discard.
    pub fn switch_branch(&self, name: &str) -> Result<()> {
        validate_rev(name)?;
        self.write(&["switch", name]).map(|_| ())
    }

    /// Delete a local branch. `force` (unmerged) requires explicit confirmation. Current branch cannot be deleted.
    pub fn delete_branch(&self, name: &str, force: bool, confirmed: bool) -> Result<()> {
        validate_ref_name(name)?;
        if !confirmed { return Err(GitError::ConfirmationRequired(format!("delete branch {name}"))); }
        self.write(&["branch", if force { "-D" } else { "-d" }, name]).map(|_| ())
    }

    /// Rename a LOCAL branch only. Never overwrites an existing branch, never touches the working tree or other branches, and keeps
    /// local commits and uncommitted work as they are. The remote is not changed.
    pub fn rename_branch(&self, old: &str, new: &str) -> Result<RenameOutcome> {
        validate_ref_name(old)?; validate_ref_name(new)?;
        if old == new { return Err(GitError::Invalid("the new name is the same as the current name".into())); }
        let exists = |n: &str| self.read(&["show-ref", "--verify", "-q", &format!("refs/heads/{n}")]).map(|o| o.ok()).unwrap_or(false);
        if !exists(old) { return Err(GitError::Invalid(format!("there is no local branch named {old}"))); }
        if exists(new) { return Err(GitError::Invalid(format!("a branch named {new} already exists; choose another name (nothing was changed)"))); }
        // `refs/heads/a` and `refs/heads/a/b` cannot coexist
        let all = self.read_ok(&["for-each-ref", "--format=%(refname:short)", "refs/heads"])?.out();
        if let Some(c) = all.lines().find(|l| l.starts_with(&format!("{new}/")) || new.starts_with(&format!("{l}/"))) { return Err(GitError::Invalid(format!("the name {new} conflicts with the existing branch {c}"))); }
        let was_current = self.status()?.branch.as_deref() == Some(old);
        let upstream = self.read(&["rev-parse", "--abbrev-ref", &format!("{old}@{{upstream}}")]).ok().filter(|o| o.ok()).map(|o| o.out().trim().to_string()).filter(|s| !s.is_empty());
        let remote_default = self.remote_default_branch();
        self.write(&["branch", "-m", old, new])?;
        Ok(RenameOutcome { old: old.into(), new: new.into(), was_current, upstream, was_remote_default: remote_default.as_deref() == Some(old) })
    }
    /// The branch `origin/HEAD` points at (as of the last fetch), if known.
    pub fn remote_default_branch(&self) -> Option<String> {
        let o = self.read(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).ok().filter(|o| o.ok())?;
        o.out().trim().strip_prefix("origin/").map(String::from)
    }
    pub fn set_upstream(&self, branch: &str, upstream: &str) -> Result<()> {
        validate_ref_name(branch)?; validate_rev(upstream)?;
        self.write(&["branch", "--set-upstream-to", upstream, branch]).map(|_| ())
    }

    /// Merge `branch` into the current branch. Refuses on a dirty tree unless the caller passes `allow_dirty`.
    pub fn merge(&self, branch: &str, allow_dirty: bool) -> Result<MergeOutcome> {
        validate_rev(branch)?;
        let st = self.status()?;
        if st.merge_in_progress { return Err(GitError::Invalid("a merge is already in progress".into())); }
        if !st.clean && !allow_dirty {
            return Err(GitError::DirtyWorkingTree("commit or discard local changes before merging".into()));
        }
        let o = self.write_raw(&["merge", "--no-edit", "--no-ff", "--no-stat", branch])?;
        self.interpret_merge(o)
    }

    pub(crate) fn interpret_merge(&self, o: crate::Output) -> Result<MergeOutcome> {
        if o.ok() {
            let out = o.out();
            return Ok(MergeOutcome { fast_forward: out.contains("Fast-forward"), already_up_to_date: out.contains("Already up to date"), message: out.trim().into() });
        }
        let st = self.status()?;
        let conf: Vec<String> = st.changes.iter().filter(|c| c.conflicted).map(|c| c.path.clone()).collect();
        if !conf.is_empty() { return Err(GitError::Conflicts(conf)); }
        Err(crate::repo::classify(o).unwrap_err())
    }

    /// Branch comparison: commits unique to each side.
    pub fn compare(&self, base: &str, head: &str) -> Result<(u32, u32)> {
        validate_rev(base)?; validate_rev(head)?;
        let spec = format!("{base}...{head}");
        let o = self.read_ok(&["rev-list", "--left-right", "--count", &spec])?;
        let s = o.out();
        let mut p = s.split_whitespace();
        Ok((p.next().and_then(|x| x.parse().ok()).unwrap_or(0), p.next().and_then(|x| x.parse().ok()).unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn track() { assert_eq!(super::parse_track("[ahead 5, behind 2]"), (5, 2)); assert_eq!(super::parse_track("[behind 1]"), (0, 1)); assert_eq!(super::parse_track(""), (0, 0)); }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RenameOutcome { pub old: String, pub new: String, pub was_current: bool, pub upstream: Option<String>, pub was_remote_default: bool }
