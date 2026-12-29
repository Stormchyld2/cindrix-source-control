use crate::error::Result;
use crate::repo::Repo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IgnorePreview {
    /// Files currently untracked that the new rules would hide.
    pub newly_ignored_untracked: Vec<String>,
    /// Files already tracked that match the rules: still tracked; .gitignore does not remove them from history or the index.
    pub tracked_but_matching: Vec<String>,
}

impl Repo {
    pub fn read_gitignore(&self) -> Result<String> {
        let p = self.root.join(".gitignore");
        Ok(if p.exists() { String::from_utf8_lossy(&std::fs::read(p)?).into_owned() } else { String::new() })
    }

    /// Preview a candidate .gitignore without writing it: evaluates rules with a temporary excludes file.
    pub fn preview_gitignore(&self, content: &str) -> Result<IgnorePreview> {
        let tmp = self.git_dir()?.join("cindrix-ignore-preview");
        std::fs::write(&tmp, content)?;
        let tmp_s = tmp.to_string_lossy().to_string();
        let ex = format!("--exclude-from={tmp_s}");
        let res = (|| {
            let un = self.read_ok(&["ls-files", "-z", "--others", &ex])?; // untracked files NOT ignored by the candidate
            let all = self.read_ok(&["ls-files", "-z", "--others", "--exclude-standard"])?;
            let kept: std::collections::HashSet<String> = un.out().split('\0').filter(|s| !s.is_empty()).map(String::from).collect();
            let _ = all;
            let all_untracked = self.read_ok(&["ls-files", "-z", "--others"])?;
            let newly: Vec<String> = all_untracked.out().split('\0').filter(|s| !s.is_empty() && !kept.contains(*s)).map(String::from).collect();
            let tracked = self.read_ok(&["ls-files", "-z", "-c", "-i", &ex])?;
            let tracked_m: Vec<String> = tracked.out().split('\0').filter(|s| !s.is_empty()).map(String::from).collect();
            Ok(IgnorePreview { newly_ignored_untracked: newly, tracked_but_matching: tracked_m })
        })();
        let _ = std::fs::remove_file(&tmp);
        res
    }

    /// Write .gitignore atomically (temp file + rename), preserving the content exactly as supplied.
    pub fn write_gitignore(&self, content: &str) -> Result<()> {
        let p = self.root.join(".gitignore");
        let tmp = self.root.join(".gitignore.cindrix-tmp");
        std::fs::write(&tmp, content)?;
        std::fs::rename(&tmp, &p).map_err(|e| { let _ = std::fs::remove_file(&tmp); e })?;
        Ok(())
    }
}
