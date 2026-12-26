use crate::error::{GitError, Result};
use crate::exec::redact;
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Remote { pub name: String, pub fetch_url: String, pub push_url: String }

impl Repo {
    /// Remotes with URLs redacted (credentials embedded in URLs are never returned).
    pub fn remotes(&self) -> Result<Vec<Remote>> {
        // Raw configured values (not `insteadOf`-rewritten), credentials redacted.
        let o = self.read(&["config", "--get-regexp", r"^remote\..*\.(url|pushurl)$"])?;
        let mut map: std::collections::BTreeMap<String, Remote> = Default::default();
        for l in o.out().lines() {
            let Some((key, val)) = l.split_once(' ') else { continue };
            let Some(rest) = key.strip_prefix("remote.") else { continue };
            let Some((name, kind)) = rest.rsplit_once('.') else { continue };
            let e = map.entry(name.into()).or_insert(Remote { name: name.into(), fetch_url: String::new(), push_url: String::new() });
            if kind.eq_ignore_ascii_case("url") { e.fetch_url = redact(val); if e.push_url.is_empty() { e.push_url = redact(val); } } else { e.push_url = redact(val); }
        }
        Ok(map.into_values().collect())
    }

    /// Add a remote. If the name exists with a different URL this fails with `RemoteExists`
    /// (never silently repoints). Same URL is a no-op.
    pub fn add_remote(&self, name: &str, url: &str) -> Result<()> {
        validate_remote_name(name)?; validate_remote_url(url)?;
        if let Some(r) = self.remotes()?.into_iter().find(|r| r.name == name) {
            let same = redact(url) == r.fetch_url;
            return if same { Ok(()) } else { Err(GitError::RemoteExists { name: name.into(), existing: r.fetch_url }) };
        }
        self.write(&["remote", "add", "--", name, url]).map(|_| ())
    }

    /// Explicitly repoint an existing remote. Requires the caller to confirm after showing old/new URLs.
    pub fn set_remote_url(&self, name: &str, url: &str, confirmed: bool) -> Result<()> {
        validate_remote_name(name)?; validate_remote_url(url)?;
        if !confirmed { return Err(GitError::ConfirmationRequired(format!("repoint remote {name}"))); }
        self.write(&["remote", "set-url", "--", name, url]).map(|_| ())
    }

    pub fn remove_remote(&self, name: &str, confirmed: bool) -> Result<()> {
        validate_remote_name(name)?;
        if !confirmed { return Err(GitError::ConfirmationRequired(format!("remove remote {name}"))); }
        self.write(&["remote", "remove", name]).map(|_| ())
    }
}
