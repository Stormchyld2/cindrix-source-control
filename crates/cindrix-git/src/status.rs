use crate::error::Result;
use crate::repo::Repo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind { Modified, Added, Deleted, Renamed, Copied, TypeChanged, Untracked, Conflicted, None }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub orig_path: Option<String>,
    /// Change recorded in the index (staged), `None` when nothing is staged.
    pub staged: ChangeKind,
    /// Change in the working tree relative to the index.
    pub unstaged: ChangeKind,
    pub conflicted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct RepoStatus {
    pub branch: Option<String>,
    pub detached: bool,
    pub head_oid: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// True once an upstream exists; counts come from the last fetch and are stale until the next fetch.
    pub counts_from_last_fetch: bool,
    /// Upstream is configured but the remote branch does not exist (never pushed, or deleted on the remote).
    pub upstream_gone: bool,
    pub changes: Vec<FileChange>,
    pub merge_in_progress: bool,
    pub rebase_in_progress: bool,
    pub clean: bool,
}

fn kind(c: char) -> ChangeKind {
    match c {
        'M' => ChangeKind::Modified,
        'A' => ChangeKind::Added,
        'D' => ChangeKind::Deleted,
        'R' => ChangeKind::Renamed,
        'C' => ChangeKind::Copied,
        'T' => ChangeKind::TypeChanged,
        _ => ChangeKind::None,
    }
}

/// Parse `git status --porcelain=v2 -z --branch --untracked-files=all` output.
pub fn parse_status(raw: &[u8]) -> RepoStatus {
    let text = String::from_utf8_lossy(raw);
    let mut st = RepoStatus::default();
    let mut saw_ab = false;
    let mut it = text.split('\0');
    while let Some(rec) = it.next() {
        if rec.is_empty() { continue; }
        if let Some(h) = rec.strip_prefix("# ") {
            let mut p = h.splitn(2, ' ');
            match (p.next(), p.next()) {
                (Some("branch.oid"), Some(v)) => st.head_oid = if v == "(initial)" { None } else { Some(v.to_string()) },
                (Some("branch.head"), Some(v)) => {
                    if v == "(detached)" { st.detached = true } else { st.branch = Some(v.to_string()) }
                }
                (Some("branch.upstream"), Some(v)) => st.upstream = Some(v.to_string()),
                (Some("branch.ab"), Some(v)) => {
                    saw_ab = true;
                    for tok in v.split(' ') {
                        if let Some(a) = tok.strip_prefix('+') { st.ahead = a.parse().unwrap_or(0) }
                        if let Some(b) = tok.strip_prefix('-') { st.behind = b.parse().unwrap_or(0) }
                    }
                }
                _ => {}
            }
            continue;
        }
        let mut chars = rec.chars();
        match chars.next() {
            Some('1') => {
                // 1 XY sub mH mI mW hH hI path
                let f: Vec<&str> = rec.splitn(9, ' ').collect();
                if f.len() == 9 {
                    let xy: Vec<char> = f[1].chars().collect();
                    st.changes.push(FileChange { path: f[8].to_string(), orig_path: None, staged: kind(xy[0]), unstaged: kind(xy[1]), conflicted: false });
                }
            }
            Some('2') => {
                // 2 XY sub mH mI mW hH hI Xscore path \0 origPath
                let f: Vec<&str> = rec.splitn(10, ' ').collect();
                let orig = it.next().map(|s| s.to_string());
                if f.len() == 10 {
                    let xy: Vec<char> = f[1].chars().collect();
                    st.changes.push(FileChange { path: f[9].to_string(), orig_path: orig, staged: kind(xy[0]), unstaged: kind(xy[1]), conflicted: false });
                }
            }
            Some('u') => {
                // u XY sub m1 m2 m3 mW h1 h2 h3 path
                let f: Vec<&str> = rec.splitn(11, ' ').collect();
                if f.len() == 11 {
                    st.changes.push(FileChange { path: f[10].to_string(), orig_path: None, staged: ChangeKind::Conflicted, unstaged: ChangeKind::Conflicted, conflicted: true });
                }
            }
            Some('?') => {
                if let Some(p) = rec.strip_prefix("? ") {
                    st.changes.push(FileChange { path: p.to_string(), orig_path: None, staged: ChangeKind::None, unstaged: ChangeKind::Untracked, conflicted: false });
                }
            }
            _ => {}
        }
    }
    st.counts_from_last_fetch = st.upstream.is_some() && saw_ab;
    st.upstream_gone = st.upstream.is_some() && !saw_ab;
    st.clean = st.changes.is_empty();
    st
}

impl Repo {
    pub fn status(&self) -> Result<RepoStatus> {
        let o = self.read_ok(&["status", "--porcelain=v2", "-z", "--branch", "--untracked-files=all"])?;
        let mut st = parse_status(&o.stdout);
        if let Ok(gd) = self.git_dir() {
            st.merge_in_progress = gd.join("MERGE_HEAD").exists();
            st.rebase_in_progress = gd.join("rebase-merge").exists() || gd.join("rebase-apply").exists();
        }
        Ok(st)
    }

    pub fn stage(&self, paths: &[String]) -> Result<()> {
        if paths.is_empty() { return Ok(()); }
        for p in paths { crate::validate::validate_rel_path(p)?; }
        let mut a: Vec<&str> = vec!["add", "-A", "--"];
        a.extend(paths.iter().map(|s| s.as_str()));
        self.write(&a).map(|_| ())
    }
    pub fn stage_all(&self) -> Result<()> { self.write(&["add", "-A"]).map(|_| ()) }

    pub fn unstage(&self, paths: &[String]) -> Result<()> {
        if paths.is_empty() { return Ok(()); }
        for p in paths { crate::validate::validate_rel_path(p)?; }
        let has_head = self.has_commits();
        let mut a: Vec<&str> = if has_head { vec!["restore", "--staged", "--"] } else { vec!["rm", "--cached", "-r", "-q", "--"] };
        a.extend(paths.iter().map(|s| s.as_str()));
        self.write(&a).map(|_| ())
    }
    pub fn unstage_all(&self) -> Result<()> {
        if self.has_commits() { self.write(&["restore", "--staged", "--", "."]).map(|_| ()) } else { self.write(&["rm", "--cached", "-r", "-q", "--", "."]).map(|_| ()) }
    }

    /// Discard unstaged working-tree changes of the given paths. Destructive: requires `confirmed`.
    /// Untracked files are deleted only when listed explicitly and `confirmed`.
    pub fn discard(&self, paths: &[String], confirmed: bool) -> Result<()> {
        if !confirmed {
            return Err(crate::GitError::ConfirmationRequired("discarding changes cannot be undone".into()));
        }
        let st = self.status()?;
        for p in paths {
            crate::validate::validate_rel_path(p)?;
            let ch = st.changes.iter().find(|c| &c.path == p);
            match ch {
                Some(c) if c.unstaged == ChangeKind::Untracked => {
                    let abs = self.abs(p)?;
                    if abs.is_file() || abs.is_symlink() { std::fs::remove_file(abs)?; }
                }
                Some(c) if c.conflicted => {
                    return Err(crate::GitError::Invalid(format!("{p} is conflicted; resolve it instead")));
                }
                Some(_) => { self.write(&["restore", "--worktree", "--", p])?; }
                None => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_v2() {
        let raw = b"# branch.oid abc123\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\01 .M N... 100644 100644 100644 a b caf\xc3\xa9 \xc3\xbc.txt\01 A. N... 000000 100644 100644 0 b new.txt\0? u.txt\0u UU N... 1 2 3 4 a b c conflict.md\0";
        let s = parse_status(raw);
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!((s.ahead, s.behind), (2, 1));
        assert_eq!(s.changes.len(), 4);
        assert_eq!(s.changes[0].path, "café ü.txt");
        assert_eq!(s.changes[0].unstaged, ChangeKind::Modified);
        assert_eq!(s.changes[1].staged, ChangeKind::Added);
        assert_eq!(s.changes[2].unstaged, ChangeKind::Untracked);
        assert!(s.changes[3].conflicted);
    }
}
