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
    /// Create a repository for the authenticated user (or an organization). Private by default. Created empty.
    pub fn create_repo(&self, org: Option<&str>, name: &str, description: &str, private: bool) -> Result<RemoteRepo> {
        self.create_repo_with(org, name, description, private, &RepoInit::default())
    }
    /// Create with optional GitHub-side initialization (README, .gitignore template, license). Never pushes anything of ours.
    pub fn create_repo_with(&self, org: Option<&str>, name: &str, description: &str, private: bool, init: &RepoInit) -> Result<RemoteRepo> {
        check_slug(name)?;
        let path = match org { Some(o) => { check_slug(o)?; format!("/orgs/{o}/repos") } None => "/user/repos".to_string() };
        let mut b = json!({ "name": name, "description": description, "private": private, "auto_init": init.auto_init });
        if let Some(g) = &init.gitignore_template { check_template(g)?; b["gitignore_template"] = json!(g); }
        if let Some(l) = &init.license_template { check_template(l)?; b["license_template"] = json!(l); }
        Ok(conv(self.send_json::<RawRepo>("POST", &path, &b)?))
    }
    /// Change visibility and read the repository back, so the caller can verify what GitHub actually applied.
    pub fn set_visibility(&self, owner: &str, name: &str, private: bool) -> Result<RemoteRepo> {
        check_slug(owner)?; check_slug(name)?;
        let patched = conv(self.send_json::<RawRepo>("PATCH", &format!("/repos/{owner}/{name}"), &json!({ "private": private }))?);
        let _ = patched;
        self.get_repo(owner, name)
    }
    /// Rename a branch on GitHub (also moves the default-branch pointer and redirects when applicable).
    pub fn rename_branch(&self, owner: &str, name: &str, branch: &str, new_name: &str) -> Result<String> {
        check_slug(owner)?; check_slug(name)?;
        for b in [branch, new_name] { if b.is_empty() || b.starts_with('-') || b.contains("..") || b.contains(' ') || b.contains('\\') { return Err(crate::GhError::Invalid(format!("not a valid branch name: {b}"))); } }
        let enc = |s: &str| s.split('/').map(|p| p.replace('%', "%25").replace('#', "%23").replace('?', "%3F")).collect::<Vec<_>>().join("/");
        let v: Value = self.send_json("POST", &format!("/repos/{owner}/{name}/branches/{}/rename", enc(branch)), &json!({ "new_name": new_name }))?;
        Ok(v.get("name").and_then(|n| n.as_str()).unwrap_or(new_name).to_string())
    }
    /// Create a repository from a template repository the account can use.
    pub fn create_from_template(&self, tpl_owner: &str, tpl_name: &str, owner: &str, name: &str, description: &str, private: bool) -> Result<RemoteRepo> {
        for s in [tpl_owner, tpl_name, owner, name] { check_slug(s)?; }
        Ok(conv(self.send_json::<RawRepo>("POST", &format!("/repos/{tpl_owner}/{tpl_name}/generate"),
            &json!({ "owner": owner, "name": name, "description": description, "private": private }))?))
    }
    /// Read-only listing / content of a path in a repository at a ref (GitHub contents API). Nothing is written or cloned.
    pub fn contents(&self, owner: &str, name: &str, git_ref: &str, path: &str) -> Result<Value> {
        check_slug(owner)?; check_slug(name)?;
        if git_ref.is_empty() || git_ref.chars().any(|c| c.is_control()) || git_ref.contains("..") { return Err(GhError::Invalid("That branch or tag name is not valid.".into())); }
        if path.contains('\\') || path.starts_with('/') || path.split('/').any(|p| p == ".." || p == ".") { return Err(GhError::Invalid("That path is not valid.".into())); }
        let enc = |s: &str| -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() };
        let p = path.split('/').filter(|x| !x.is_empty()).map(enc).collect::<Vec<_>>().join("/");
        self.get_json(&format!("/repos/{owner}/{name}/contents/{p}?ref={}", enc(git_ref)))
    }
    pub fn list_branches(&self, owner: &str, name: &str) -> Result<Vec<String>> {
        check_slug(owner)?; check_slug(name)?;
        let v: Vec<Value> = self.paginate(&format!("/repos/{owner}/{name}/branches?per_page=100"), 10, |v| v)?;
        Ok(v.iter().filter_map(|b| b.get("name").and_then(|n| n.as_str()).map(String::from)).collect())
    }
}

#[derive(Debug, Clone, Default)]
pub struct RepoInit { pub auto_init: bool, pub gitignore_template: Option<String>, pub license_template: Option<String> }
fn check_template(s: &str) -> Result<()> {
    if s.is_empty() || s.len() > 60 || !s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-')) { return Err(crate::GhError::Invalid(format!("not a valid template name: {s}"))); }
    Ok(())
}
pub(crate) fn check_slug(s: &str) -> Result<()> {
    if s.is_empty() || s.len() > 100 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') || s == "." || s == ".." {
        return Err(GhError::Invalid(format!("invalid owner/repository name: {s}")));
    }
    Ok(())
}
