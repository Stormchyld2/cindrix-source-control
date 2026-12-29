use crate::client::Client;
use crate::error::{GhError, Result};
use crate::repos::check_slug;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseAsset { pub id: u64, pub name: String, pub size: u64, pub download_count: u64, pub content_type: Option<String>, pub state: Option<String> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Release {
    pub id: u64, pub tag_name: String, pub name: Option<String>, pub body: Option<String>, pub draft: bool, pub prerelease: bool,
    pub target_commitish: Option<String>, pub created_at: Option<String>, pub published_at: Option<String>, pub html_url: String,
    #[serde(default)] pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReleaseDraft { pub tag_name: String, pub target_commitish: Option<String>, pub name: String, pub body: String, pub draft: bool, pub prerelease: bool, pub make_latest: Option<bool> }

fn rp(o: &str, r: &str) -> Result<String> { check_slug(o)?; check_slug(r)?; Ok(format!("/repos/{o}/{r}")) }

impl Client {
    pub fn list_releases(&self, o: &str, r: &str) -> Result<Vec<Release>> { self.paginate(&format!("{}/releases?per_page=100", rp(o, r)?), 10, |v| v) }
    pub fn get_latest_release(&self, o: &str, r: &str) -> Result<Option<Release>> {
        match self.get_json::<Release>(&format!("{}/releases/latest", rp(o, r)?)) { Ok(x) => Ok(Some(x)), Err(GhError::NotFound(_)) => Ok(None), Err(e) => Err(e) }
    }
    /// Create a release for an existing remote tag (or let GitHub create the tag from `target_commitish`).
    /// The caller must have confirmed publication; `draft` releases are not publicly visible.
    pub fn create_release(&self, o: &str, r: &str, d: &ReleaseDraft) -> Result<Release> {
        if d.tag_name.trim().is_empty() { return Err(GhError::Invalid("a tag is required".into())); }
        let mut b = json!({ "tag_name": d.tag_name, "name": d.name, "body": d.body, "draft": d.draft, "prerelease": d.prerelease });
        if let Some(t) = &d.target_commitish { b["target_commitish"] = Value::String(t.clone()); }
        if let Some(l) = d.make_latest { b["make_latest"] = Value::String(l.to_string()); }
        self.send_json("POST", &format!("{}/releases", rp(o, r)?), &b)
    }
    pub fn update_release(&self, o: &str, r: &str, id: u64, d: &ReleaseDraft) -> Result<Release> {
        let mut b = json!({ "tag_name": d.tag_name, "name": d.name, "body": d.body, "draft": d.draft, "prerelease": d.prerelease });
        if let Some(l) = d.make_latest { b["make_latest"] = Value::String(l.to_string()); }
        self.send_json("PATCH", &format!("{}/releases/{id}", rp(o, r)?), &b)
    }
    /// Upload one approved attachment from a user-selected file.
    pub fn upload_asset(&self, o: &str, r: &str, release_id: u64, file: &Path) -> Result<ReleaseAsset> {
        let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| GhError::Invalid("bad file name".into()))?;
        let data = std::fs::read(file)?;
        let url = format!("{}{}/releases/{release_id}/assets?name={}", self.upload_base, rp(o, r)?, urlenc(name));
        let resp = self.raw("POST", &url, None, Some(("application/octet-stream", &data)), true)?;
        resp.json()
    }
    pub fn download_asset(&self, o: &str, r: &str, a: &ReleaseAsset, dir: &Path) -> Result<std::path::PathBuf> {
        let b = self.get_following_redirect_accept(&format!("{}/releases/assets/{}", rp(o, r)?, a.id), "application/octet-stream")?;
        crate::actions::save_download(dir, &a.name, &b)
    }
}

fn urlenc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
