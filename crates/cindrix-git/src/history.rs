use crate::error::{GitError, Result};
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitSummary {
    pub sha: String,
    pub short: String,
    pub author: String,
    pub email: String,
    pub date_iso: String,
    pub subject: String,
    pub refs: Vec<String>,
    pub parents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChangedFile { pub path: String, pub status: String, pub additions: Option<u32>, pub deletions: Option<u32> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitDetail { pub summary: CommitSummary, pub body: String, pub files: Vec<ChangedFile> }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LogQuery {
    pub rev: Option<String>,
    pub skip: usize,
    pub limit: usize,
    pub search: Option<String>,
    pub author: Option<String>,
    pub since: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommitOptions { pub message: String, pub author_name: Option<String>, pub author_email: Option<String> }

const FMT: &str = "%H%x1f%h%x1f%an%x1f%ae%x1f%aI%x1f%s%x1f%D%x1f%P%x1e";

fn parse_log(s: &str) -> Vec<CommitSummary> {
    s.split('\x1e').filter_map(|r| {
        let r = r.trim_start_matches('\n');
        if r.is_empty() { return None; }
        let f: Vec<&str> = r.split('\x1f').collect();
        if f.len() < 8 { return None; }
        Some(CommitSummary {
            sha: f[0].into(), short: f[1].into(), author: f[2].into(), email: f[3].into(), date_iso: f[4].into(), subject: f[5].into(),
            refs: f[6].split(", ").filter(|x| !x.is_empty()).map(|x| x.to_string()).collect(),
            parents: f[7].split(' ').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect(),
        })
    }).collect()
}

impl Repo {
    pub fn log(&self, q: &LogQuery) -> Result<Vec<CommitSummary>> {
        if let Some(r) = &q.rev { validate_rev(r)?; }
        if let Some(p) = &q.path { validate_rel_path(p)?; }
        if !self.has_commits() { return Ok(vec![]); }
        let fmt = format!("--format={FMT}");
        let skip = format!("--skip={}", q.skip);
        let limit = format!("--max-count={}", if q.limit == 0 { 200 } else { q.limit });
        let mut a: Vec<String> = vec!["log".into(), "--no-color".into(), "--decorate=short".into(), fmt, skip, limit];
        if let Some(s) = &q.search { a.push("-i".into()); a.push(format!("--grep={s}")); }
        if let Some(s) = &q.author { a.push(format!("--author={s}")); }
        if let Some(s) = &q.since { a.push(format!("--since={s}")); }
        if let Some(r) = &q.rev { validate_rev(r)?; a.push(r.clone()); }
        if let Some(p) = &q.path { validate_rel_path(p)?; a.push("--".into()); a.push(p.clone()); }
        let refs: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
        let o = self.read_ok(&refs)?;
        Ok(parse_log(&o.out()))
    }

    pub fn commit_count(&self, rev: Option<&str>) -> Result<u64> {
        if !self.has_commits() { return Ok(0); }
        let r = rev.unwrap_or("HEAD");
        validate_rev(r)?;
        Ok(self.read_ok(&["rev-list", "--count", r])?.out().trim().parse().unwrap_or(0))
    }

    pub fn commit_detail(&self, sha: &str) -> Result<CommitDetail> {
        validate_rev(sha)?;
        let fmt = format!("--format={FMT}%B");
        let o = self.read_ok(&["show", "--no-color", "-s", &fmt, sha])?;
        let text = o.out();
        let (head, body) = text.split_once('\x1e').unwrap_or((&text, ""));
        let summary = parse_log(&format!("{head}\x1e")).into_iter().next().ok_or_else(|| GitError::Invalid("unknown commit".into()))?;
        let ns = self.read_ok(&["show", "--no-color", "--format=", "--numstat", "-z", "--no-renames", sha])?;
        let st = self.read_ok(&["show", "--no-color", "--format=", "--name-status", "-z", "--no-renames", sha])?;
        let mut stat_map = std::collections::HashMap::new();
        for rec in ns.out().split('\0').filter(|r| !r.trim().is_empty()) {
            let f: Vec<&str> = rec.trim_start_matches('\n').splitn(3, '\t').collect();
            if f.len() == 3 { stat_map.insert(f[2].to_string(), (f[0].parse().ok(), f[1].parse().ok())); }
        }
        let so = st.out();
        let mut it = so.split('\0').map(|s| s.trim_start_matches('\n')).filter(|s| !s.is_empty());
        let mut files = vec![];
        while let (Some(s), Some(p)) = (it.next(), it.next()) {
            let (a, d) = stat_map.get(p).copied().unwrap_or((None, None));
            files.push(ChangedFile { path: p.into(), status: s.into(), additions: a, deletions: d });
        }
        Ok(CommitDetail { summary, body: body.trim().to_string(), files })
    }

    pub fn commit_file_diff(&self, sha: &str, path: &str) -> Result<crate::FileDiff> {
        validate_rev(sha)?; validate_rel_path(path)?;
        let o = self.read_ok(&["show", "--no-color", "--no-ext-diff", "--no-textconv", "--format=", "--unified=3", sha, "--", path])?;
        Ok(crate::parse_unified(path, &o.out()))
    }

    /// Commit only what is staged. Never runs `add`. Local only: no push.
    pub fn commit(&self, o: &CommitOptions) -> Result<CommitSummary> {
        if o.message.trim().is_empty() { return Err(GitError::Invalid("commit message is empty".into())); }
        let st = self.status()?;
        if st.changes.iter().any(|c| c.conflicted) { return Err(GitError::Invalid("resolve conflicts before committing".into())); }
        if !st.changes.iter().any(|c| c.staged != crate::ChangeKind::None) && !st.merge_in_progress {
            return Err(GitError::NothingStaged);
        }
        let mut args: Vec<String> = vec![];
        if let Some(n) = &o.author_name { args.push("-c".into()); args.push(format!("user.name={n}")); }
        if let Some(e) = &o.author_email { args.push("-c".into()); args.push(format!("user.email={e}")); }
        args.extend(["commit".into(), "--cleanup=strip".into(), "-F".into(), "-".into()]);
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        if let Err(e) = self.write_stdin(&refs, o.message.as_bytes()) {
            // A non-zero exit with hooks installed and no identity problem is a hook rejection.
            if let GitError::Failed { message, .. } = &e {
                if self.has_commit_hooks() { return Err(GitError::HookFailed(message.clone())); }
            }
            return Err(e);
        }
        self.log(&LogQuery { limit: 1, ..Default::default() })?.into_iter().next().ok_or_else(|| GitError::Invalid("commit not found after commit".into()))
    }

    fn has_commit_hooks(&self) -> bool {
        let dir = self.read(&["rev-parse", "--git-path", "hooks"]).ok().map(|o| o.out().trim().to_string()).unwrap_or_default();
        let base = if std::path::Path::new(&dir).is_absolute() { std::path::PathBuf::from(&dir) } else { self.root.join(&dir) };
        ["pre-commit", "prepare-commit-msg", "commit-msg"].iter().any(|h| base.join(h).is_file())
    }

    /// Identity as Git resolves it (effective config), without secrets.
    pub fn identity(&self) -> (Option<String>, Option<String>) {
        let g = |k: &str| self.read(&["config", "--get", k]).ok().filter(|o| o.ok()).map(|o| o.out().trim().to_string()).filter(|s| !s.is_empty());
        (g("user.name"), g("user.email"))
    }

    /// Preview of restoring `path` to its content at `rev`: unified diff working-copy → rev.
    pub fn restore_preview(&self, rev: &str, path: &str) -> Result<crate::FileDiff> {
        validate_rev(rev)?; validate_rel_path(path)?;
        let o = self.read_ok(&["diff", "--no-color", "--no-ext-diff", "--no-textconv", "-R", rev, "--", path])?;
        Ok(crate::parse_unified(path, &o.out()))
    }

    /// Restore one file's working-tree content from `rev`. Other files are untouched.
    /// Refuses to overwrite uncommitted edits to that same file unless `confirmed`.
    pub fn restore_file(&self, rev: &str, path: &str, confirmed: bool) -> Result<()> {
        validate_rev(rev)?; validate_rel_path(path)?;
        let st = self.status()?;
        if let Some(c) = st.changes.iter().find(|c| c.path == path) {
            if c.conflicted { return Err(GitError::Invalid("file is conflicted".into())); }
            if c.unstaged != crate::ChangeKind::None && !confirmed {
                return Err(GitError::ConfirmationRequired(format!("{path} has uncommitted edits that would be overwritten")));
            }
        }
        self.write(&["restore", "--source", rev, "--worktree", "--", path]).map(|_| ())
    }

    /// Revert a commit (creates a new local commit). Stops on conflicts; user resolves or aborts.
    pub fn revert_commit(&self, sha: &str) -> Result<()> {
        validate_rev(sha)?;
        let st = self.status()?;
        if !st.clean { return Err(GitError::DirtyWorkingTree("commit or discard local changes before reverting".into())); }
        let o = self.write_raw(&["revert", "--no-edit", sha])?;
        if o.ok() { return Ok(()); }
        let st = self.status()?;
        let conf: Vec<String> = st.changes.iter().filter(|c| c.conflicted).map(|c| c.path.clone()).collect();
        if !conf.is_empty() { Err(GitError::Conflicts(conf)) } else { Err(crate::repo::classify(o).unwrap_err()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn log_parse() {
        let s = "aaa\x1faa\x1fA B\x1fa@b\x1f2026-01-01T00:00:00+00:00\x1fsubj\x1fHEAD -> main, tag: v1\x1fp1 p2\x1e\n";
        let c = parse_log(s);
        assert_eq!(c[0].refs, vec!["HEAD -> main", "tag: v1"]);
        assert_eq!(c[0].parents.len(), 2);
    }
}
