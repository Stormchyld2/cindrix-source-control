use crate::error::{GitError, Result};
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tag { pub name: String, pub sha: String, pub target: String, pub annotated: bool, pub message: String, pub date_iso: String }

impl Repo {
    pub fn tags(&self) -> Result<Vec<Tag>> {
        let fmt = "%(refname:short)%1f%(objectname:short)%1f%(*objectname:short)%1f%(objecttype)%1f%(contents:subject)%1f%(creatordate:iso-strict)";
        let o = self.read_ok(&["for-each-ref", "--sort=-creatordate", "--format", fmt, "refs/tags"])?;
        Ok(o.out().lines().filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            if f.len() < 6 { return None; }
            let annotated = f[3] == "tag";
            Some(Tag { name: f[0].into(), sha: f[1].into(), target: if annotated { f[2].into() } else { f[1].into() }, annotated, message: f[4].into(), date_iso: f[5].into() })
        }).collect())
    }
    /// Tag names currently on the remote (requires network/auth). Peeled `^{}` entries are folded.
    pub fn remote_tags(&self, remote: &str) -> Result<Vec<String>> {
        validate_remote_name(remote)?;
        let o = self.read_ok(&["ls-remote", "--tags", remote])?;
        let mut v: Vec<String> = o.out().lines().filter_map(|l| l.split('\t').nth(1)).filter_map(|r| r.strip_prefix("refs/tags/")).map(|t| t.trim_end_matches("^{}").to_string()).collect();
        v.sort(); v.dedup();
        Ok(v)
    }
    /// Create an annotated tag locally. Does not publish.
    pub fn create_tag(&self, name: &str, target: Option<&str>, message: &str) -> Result<()> {
        validate_ref_name(name)?;
        if message.trim().is_empty() { return Err(GitError::Invalid("annotated tags need a message".into())); }
        let mut a = vec!["tag", "-a", name, "-m", message];
        if let Some(t) = target { validate_rev(t)?; a.push(t); }
        self.write(&a).map(|_| ())
    }
    pub fn delete_tag(&self, name: &str, confirmed: bool) -> Result<()> {
        validate_ref_name(name)?;
        if !confirmed { return Err(GitError::ConfirmationRequired(format!("delete local tag {name}"))); }
        self.write(&["tag", "-d", name]).map(|_| ())
    }
    /// Explicit remote tag publication.
    pub fn push_tag(&self, remote: &str, name: &str) -> Result<String> {
        validate_remote_name(remote)?; validate_ref_name(name)?;
        let spec = format!("refs/tags/{name}:refs/tags/{name}");
        let o = self.write(&["push", remote, &spec])?;
        Ok(format!("{}{}", o.out(), o.stderr).trim().to_string())
    }
}
