use crate::client::Client;
use crate::error::{GhError, Result};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, serde::Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteRepo {
    pub id: u64, pub full_name: String, pub owner: String, pub name: String, pub private: bool, pub is_template: bool,
    pub default_branch: String, pub html_url: String, pub clone_url: String, pub description: Option<String>,
    pub pushed_at: Option<String>, pub permission_push: bool,
}

#[derive(Deserialize)]
struct RawRepo {
    id: u64, name: String, full_name: String, private: bool, #[serde(default)] is_template: bool, default_branch: Option<String>,
    html_url: String, clone_url: String, description: Option<String>, pushed_at: Option<String>, owner: RawOwner,
    #[serde(default)] permissions: Option<RawPerms>,
}
#[derive(Deserialize)] struct RawOwner { login: String }
#[derive(Deserialize)] struct RawPerms { #[serde(default)] push: bool }

fn conv(r: RawRepo) -> RemoteRepo {
    RemoteRepo { id: r.id, full_name: r.full_name, owner: r.owner.login, name: r.name, private: r.private, is_template: r.is_template,
        default_branch: r.default_branch.unwrap_or_else(|| "main".into()), html_url: r.html_url, clone_url: r.clone_url, description: r.description,
        pushed_at: r.pushed_at, permission_push: r.permissions.map(|p| p.push).unwrap_or(false) }
}

impl Client {
    /// All repositories the token can access (owned, collaborator, organization), including private ones. Paginated.
    pub fn list_repos(&self) -> Result<Vec<RemoteRepo>> {
        let raw: Vec<RawRepo> = self.paginate("/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member", 50, |v| v)?;
        Ok(raw.into_iter().map(conv).collect())
    }
    pub fn get_repo(&self, owner: &str, name: &str) -> Result<RemoteRepo> {
        check_slug(owner)?; check_slug(name)?;
        Ok(conv(self.get_json::<RawRepo>(&format!("/repos/{owner}/{name}"))?))
    }
    /// Create a repository for the authenticated user (or an organization). Private by default.
    pub fn create_repo(&self, org: Option<&str>, name: &str, description: &str, private: bool) -> Result<RemoteRepo> {
        check_slug(name)?;
        let path = match org { Some(o) => { check_slug(o)?; format!("/orgs/{o}/repos") } None => "/user/repos".to_string() };
        Ok(conv(self.send_json::<RawRepo>("POST", &path, &json!({ "name": name, "description": description, "private": private, "auto_init": false }))?))
    }
    /// Create a repository from a template repository the account can use.
    pub fn create_from_template(&self, tpl_owner: &str, tpl_name: &str, owner: &str, name: &str, description: &str, private: bool) -> Result<RemoteRepo> {
        for s in [tpl_owner, tpl_name, owner, name] { check_slug(s)?; }
        Ok(conv(self.send_json::<RawRepo>("POST", &format!("/repos/{tpl_owner}/{tpl_name}/generate"),
            &json!({ "owner": owner, "name": name, "description": description, "private": private }))?))
    }
    pub fn list_branches(&self, owner: &str, name: &str) -> Result<Vec<String>> {
        check_slug(owner)?; check_slug(name)?;
        let v: Vec<Value> = self.paginate(&format!("/repos/{owner}/{name}/branches?per_page=100"), 10, |v| v)?;
        Ok(v.iter().filter_map(|b| b.get("name").and_then(|n| n.as_str()).map(String::from)).collect())
    }
}

pub(crate) fn check_slug(s: &str) -> Result<()> {
    if s.is_empty() || s.len() > 100 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') || s == "." || s == ".." {
        return Err(GhError::Invalid(format!("invalid owner/repository name: {s}")));
    }
    Ok(())
}
