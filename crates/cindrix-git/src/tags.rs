use crate::error::{GitError, Result};
use crate::repo::Repo;
use crate::validate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tag {
    pub name: String, pub sha: String, pub target: String, pub annotated: bool, pub message: String, pub date_iso: String,
    /// Full object id of the tag ref (the tag object for annotated tags) and of the commit it points at.
    #[serde(default)] pub oid: String, #[serde(default)] pub commit: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteTag { pub name: String, pub oid: String, pub commit: String }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteBranch { pub name: String, pub oid: String }
/// local-only / remote-only / synchronized / divergent (same name, different object).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TagSync { LocalOnly, RemoteOnly, Synchronized, Divergent }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TagState { pub name: String, pub state: TagSync, pub local: Option<Tag>, pub remote: Option<RemoteTag> }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolvedCommit { pub oid: String, pub short: String, pub subject: String, pub input: String, pub expanded: bool, /// Reachable from a remote-tracking branch (so GitHub can see it as of the last fetch).
    pub on_remote: bool }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TagDetail { pub name: String, pub annotated: bool, pub oid: String, pub commit: String, pub commit_subject: String, pub commit_date: String, pub message: String, pub tagger: String, pub tagged_date: String }

impl Repo {
    pub fn tags(&self) -> Result<Vec<Tag>> {
        let fmt = "%(refname:short)%1f%(objectname:short)%1f%(*objectname:short)%1f%(objecttype)%1f%(contents:subject)%1f%(creatordate:iso-strict)%1f%(objectname)%1f%(*objectname)";
        let o = self.read_ok(&["for-each-ref", "--sort=-creatordate", "--format", fmt, "refs/tags"])?;
        Ok(o.out().lines().filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            if f.len() < 6 { return None; }
            let annotated = f[3] == "tag";
            let (oid, peeled) = (f.get(6).copied().unwrap_or(""), f.get(7).copied().unwrap_or(""));
            Some(Tag { name: f[0].into(), sha: f[1].into(), target: if annotated { f[2].into() } else { f[1].into() }, annotated, message: f[4].into(), date_iso: f[5].into(), oid: oid.into(), commit: if annotated { peeled.into() } else { oid.into() } })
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

    /// Remote tags with the object each points at (peeled commit for annotated tags). Network.
    pub fn remote_tag_refs(&self, remote: &str) -> Result<Vec<RemoteTag>> {
        validate_remote_name(remote)?;
        let o = self.read_ok(&["ls-remote", "--tags", remote])?;
        let mut map: std::collections::BTreeMap<String, RemoteTag> = Default::default();
        for l in o.out().lines() {
            let mut it = l.split('\t'); let (Some(oid), Some(r)) = (it.next(), it.next()) else { continue };
            let Some(t) = r.strip_prefix("refs/tags/") else { continue };
            if let Some(n) = t.strip_suffix("^{}") { let e = map.entry(n.to_string()).or_insert_with(|| RemoteTag { name: n.into(), oid: oid.into(), commit: oid.into() }); e.commit = oid.into(); }
            else { let e = map.entry(t.to_string()).or_insert_with(|| RemoteTag { name: t.into(), oid: oid.into(), commit: oid.into() }); e.oid = oid.into(); if e.commit.is_empty() { e.commit = oid.into(); } }
        }
        Ok(map.into_values().collect())
    }
    /// Branches that exist on the remote right now (so a release target is never guessed from stale local data). Network.
    pub fn remote_branch_refs(&self, remote: &str) -> Result<Vec<RemoteBranch>> {
        validate_remote_name(remote)?;
        let o = self.read_ok(&["ls-remote", "--heads", remote])?;
        Ok(o.out().lines().filter_map(|l| { let mut it = l.split('\t'); let oid = it.next()?; let r = it.next()?.strip_prefix("refs/heads/")?; Some(RemoteBranch { name: r.into(), oid: oid.into() }) }).collect())
    }
    /// Compare local and remote tags. `remote` must come from `remote_tag_refs`.
    pub fn tag_states(&self, remote: &[RemoteTag]) -> Result<Vec<TagState>> {
        let local = self.tags()?;
        let mut out = Vec::new();
        for l in &local {
            match remote.iter().find(|r| r.name == l.name) {
                None => out.push(TagState { name: l.name.clone(), state: TagSync::LocalOnly, local: Some(l.clone()), remote: None }),
                Some(r) => out.push(TagState { name: l.name.clone(), state: if r.oid == l.oid { TagSync::Synchronized } else { TagSync::Divergent }, local: Some(l.clone()), remote: Some(r.clone()) }),
            }
        }
        for r in remote { if !local.iter().any(|l| l.name == r.name) { out.push(TagState { name: r.name.clone(), state: TagSync::RemoteOnly, local: None, remote: Some(r.clone()) }); } }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }
    /// Fetch ONE remote tag without touching others. Never forces: a divergent local tag of the same name is reported, not overwritten.
    pub fn fetch_tag(&self, remote: &str, name: &str) -> Result<String> {
        validate_remote_name(remote)?; validate_ref_name(name)?;
        let spec = format!("refs/tags/{name}:refs/tags/{name}");
        let o = self.write(&["fetch", "--no-tags", remote, &spec])?;
        Ok(format!("{}{}", o.stderr, o.out()).trim().to_string())
    }
    /// Delete a tag on the remote. Separate from deleting the local tag and always requires explicit confirmation.
    pub fn delete_remote_tag(&self, remote: &str, name: &str, confirmed: bool) -> Result<String> {
        validate_remote_name(remote)?; validate_ref_name(name)?;
        if !confirmed { return Err(GitError::ConfirmationRequired(format!("delete tag {name} on {remote}"))); }
        let spec = format!(":refs/tags/{name}");
        let o = self.write(&["push", remote, &spec])?;
        Ok(format!("{}{}", o.out(), o.stderr).trim().to_string())
    }
    /// Resolve a branch, tag, full or abbreviated SHA to one commit, verifying it exists. The input is never silently replaced:
    /// `expanded` reports when a short SHA was lengthened, and ambiguity is an error.
    pub fn resolve_commit(&self, rev: &str) -> Result<ResolvedCommit> {
        validate_rev(rev)?;
        let spec = format!("{rev}^{{commit}}");
        let o = self.read(&["rev-parse", "--verify", "--quiet", &spec])?;
        let oid = o.out().trim().to_string();
        if !o.ok() || oid.len() < 40 {
            let amb = self.read(&["rev-parse", "--disambiguate", rev]).map(|x| x.out().lines().count()).unwrap_or(0);
            return Err(GitError::Invalid(if amb > 1 { format!("{rev} is ambiguous: it matches {amb} objects. Use more characters of the commit id.") } else { format!("{rev} is not a commit that exists in this repository. Fetch first if it was created elsewhere.") }));
        }
        let s = self.read_ok(&["show", "-s", "--format=%h%x1f%s", &oid])?;
        let out = s.out(); let mut p = out.trim().splitn(2, '\x1f');
        let on_remote = self.read(&["branch", "-r", "--contains", &oid]).map(|x| x.ok() && x.out().lines().any(|l| !l.contains("->") && !l.trim().is_empty())).unwrap_or(false);
        let hex = rev.chars().all(|c| c.is_ascii_hexdigit()) && rev.len() >= 4;
        Ok(ResolvedCommit { oid: oid.clone(), short: p.next().unwrap_or("").into(), subject: p.next().unwrap_or("").into(), input: rev.into(), expanded: hex && rev.len() < 40, on_remote })
    }
    /// Commit and annotation details of a local tag.
    pub fn tag_detail(&self, name: &str) -> Result<TagDetail> {
        validate_ref_name(name)?;
        let t = self.tags()?.into_iter().find(|t| t.name == name).ok_or_else(|| GitError::Invalid(format!("no local tag named {name}")))?;
        let c = self.read_ok(&["show", "-s", "--format=%s%x1f%cI", &t.commit])?; let cs = c.out(); let mut cp = cs.trim().splitn(2, '\x1f');
        let (message, tagger, tdate) = if t.annotated {
            let f = self.read_ok(&["for-each-ref", &format!("refs/tags/{name}"), "--format=%(contents)%1f%(taggername) <%(taggeremail)>%1f%(taggerdate:iso-strict)"])?;
            let s = f.out(); let mut p = s.trim_end().splitn(3, '\x1f'); (p.next().unwrap_or("").trim().to_string(), p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string())
        } else { (String::new(), String::new(), String::new()) };
        Ok(TagDetail { name: name.into(), annotated: t.annotated, oid: t.oid, commit: t.commit, commit_subject: cp.next().unwrap_or("").into(), commit_date: cp.next().unwrap_or("").into(), message, tagger, tagged_date: tdate })
    }
}
