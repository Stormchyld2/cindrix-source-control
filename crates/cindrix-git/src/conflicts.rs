use crate::error::{GitError, Result};
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictFile {
    pub path: String,
    pub binary: bool,
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    /// Working-tree content including conflict markers.
    pub working: String,
    /// Line ending detected in the working copy (`\r\n` or `\n`); preserved when saving the resolution.
    pub eol: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Side { Ours, Theirs }

fn is_bin(b: &[u8]) -> bool { b.iter().take(8000).any(|x| *x == 0) }

impl Repo {
    pub fn conflicted_paths(&self) -> Result<Vec<String>> {
        Ok(self.status()?.changes.into_iter().filter(|c| c.conflicted).map(|c| c.path).collect())
    }

    fn stage_blob(&self, n: u8, path: &str) -> Option<Vec<u8>> {
        let o = self.read(&["show", &format!(":{n}:{path}")]).ok()?;
        o.ok().then_some(o.stdout)
    }

    pub fn conflict_file(&self, path: &str) -> Result<ConflictFile> {
        validate_rel_path(path)?;
        if !self.conflicted_paths()?.iter().any(|p| p == path) {
            return Err(GitError::Invalid(format!("{path} is not conflicted")));
        }
        let (b, o, t) = (self.stage_blob(1, path), self.stage_blob(2, path), self.stage_blob(3, path));
        let work = std::fs::read(self.abs(path)?).unwrap_or_default();
        let binary = [&b, &o, &t].iter().any(|x| x.as_deref().map(is_bin).unwrap_or(false)) || is_bin(&work);
        let s = |x: Option<Vec<u8>>| x.map(|v| String::from_utf8_lossy(&v).into_owned());
        let workings = String::from_utf8_lossy(&work).into_owned();
        let eol = if workings.contains("\r\n") { "\r\n" } else { "\n" }.to_string();
        Ok(ConflictFile { path: path.into(), binary, base: s(b), ours: s(o), theirs: s(t), working: if binary { String::new() } else { workings }, eol })
    }

    /// Save an edited resolution (text files) and stage it, marking the file resolved.
    /// Rejects content that still contains conflict markers unless `allow_markers`.
    pub fn resolve_with_content(&self, path: &str, content: &str, allow_markers: bool) -> Result<()> {
        validate_rel_path(path)?;
        if !self.conflicted_paths()?.iter().any(|p| p == path) { return Err(GitError::Invalid(format!("{path} is not conflicted"))); }
        if !allow_markers && content.lines().any(|l| l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l == "=======") {
            return Err(GitError::Invalid("the resolved content still contains conflict markers".into()));
        }
        let eol = self.conflict_file(path).map(|c| c.eol).unwrap_or_else(|_| "\n".into());
        let normalized = content.replace("\r\n", "\n");
        let out = if eol == "\r\n" { normalized.replace('\n', "\r\n") } else { normalized };
        std::fs::write(self.abs(path)?, out)?;
        self.write(&["add", "--", path]).map(|_| ())
    }

    /// Choose one side wholesale (binary files, or quick resolution) and stage it.
    pub fn resolve_with_side(&self, path: &str, side: Side) -> Result<()> {
        validate_rel_path(path)?;
        if !self.conflicted_paths()?.iter().any(|p| p == path) { return Err(GitError::Invalid(format!("{path} is not conflicted"))); }
        let flag = match side { Side::Ours => "--ours", Side::Theirs => "--theirs" };
        self.write(&["checkout", flag, "--", path])?;
        self.write(&["add", "--", path]).map(|_| ())
    }

    /// Abort the current merge / rebase / revert, restoring the pre-operation state.
    pub fn abort_operation(&self) -> Result<()> {
        let gd = self.git_dir()?;
        if gd.join("MERGE_HEAD").exists() { self.write(&["merge", "--abort"]).map(|_| ()) }
        else if gd.join("rebase-merge").exists() || gd.join("rebase-apply").exists() { self.write(&["rebase", "--abort"]).map(|_| ()) }
        else if gd.join("REVERT_HEAD").exists() { self.write(&["revert", "--abort"]).map(|_| ()) }
        else { Err(GitError::Invalid("no merge, rebase or revert is in progress".into())) }
    }

    /// Continue after all conflicts are resolved: completes the merge commit or continues the rebase/revert.
    pub fn continue_operation(&self) -> Result<()> {
        if !self.conflicted_paths()?.is_empty() { return Err(GitError::Conflicts(self.conflicted_paths()?)); }
        let gd = self.git_dir()?;
        if gd.join("MERGE_HEAD").exists() { self.write(&["commit", "--no-edit"]).map(|_| ()) }
        else if gd.join("rebase-merge").exists() || gd.join("rebase-apply").exists() { self.write(&["rebase", "--continue"]).map(|_| ()) }
        else if gd.join("REVERT_HEAD").exists() { self.write(&["revert", "--continue"]).map(|_| ()) }
        else { Err(GitError::Invalid("no merge, rebase or revert is in progress".into())) }
    }
}
