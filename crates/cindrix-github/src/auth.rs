use crate::client::{Client, RateLimit};
use crate::error::{GhError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GhUser { pub login: String, pub name: Option<String>, pub avatar_url: Option<String>, pub id: u64 }

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Identity {
    pub user: GhUser,
    /// Classic tokens report scopes; fine-grained tokens and GitHub App tokens report none.
    pub scopes: Vec<String>,
    pub fine_grained: bool,
    pub rate_limit: RateLimit,
    /// Plain-language notes about missing permissions needed by features.
    pub notes: Vec<String>,
}

impl Client {
    /// Validate the token and describe what it can do. API authentication only: Git transport is tested separately.
    pub fn identity(&self) -> Result<Identity> {
        if !self.has_token() { return Err(GhError::NotConnected); }
        let r = self.request("GET", "/user", None)?;
        let user: GhUser = r.json()?;
        let scopes: Vec<String> = r.header("x-oauth-scopes").map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
        let fine = r.header("x-oauth-scopes").is_none();
        let mut notes = vec![];
        if !fine {
            if !scopes.iter().any(|s| s == "repo") { notes.push("Missing 'repo' scope: private repositories, pushing and creating repositories will not work.".into()); }
            if !scopes.iter().any(|s| s == "workflow") { notes.push("Missing 'workflow' scope: workflow files cannot be changed and workflow dispatch may be refused.".into()); }
        } else {
            notes.push("Fine-grained token: needed permissions (Contents, Actions, Administration for new repositories, Metadata) are verified when each feature is used.".into());
        }
        Ok(Identity { user, scopes, fine_grained: fine, rate_limit: r.rate_limit(), notes })
    }
}

// ---- Device authorization flow (requires a registered OAuth App client id) ----

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceCode { pub device_code: String, pub user_code: String, pub verification_uri: String, pub expires_in: u64, pub interval: u64 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicePoll { Pending, SlowDown(u64), Token(String), Denied, Expired }

fn form_client() -> Client { Client::with_base("https://github.com", "https://github.com", None) }

/// Start device authorization. `base` is `https://github.com` (overridable for tests).
pub fn device_start(base: &str, client_id: &str, scopes: &str) -> Result<DeviceCode> {
    if client_id.trim().is_empty() { return Err(GhError::Invalid("no OAuth client id configured; use a personal access token instead".into())); }
    let c = if base == "https://github.com" { form_client() } else { Client::with_base(base, base, None) };
    c.send_json("POST", &format!("{}/login/device/code", c.api_base), &serde_json::json!({ "client_id": client_id, "scope": scopes }))
}

pub fn device_poll(base: &str, client_id: &str, device_code: &str) -> Result<DevicePoll> {
    let c = if base == "https://github.com" { form_client() } else { Client::with_base(base, base, None) };
    let v: serde_json::Value = c.send_json("POST", &format!("{}/login/oauth/access_token", c.api_base), &serde_json::json!({
        "client_id": client_id, "device_code": device_code, "grant_type": "urn:ietf:params:oauth:grant-type:device_code" }))?;
    if let Some(t) = v.get("access_token").and_then(|x| x.as_str()) { return Ok(DevicePoll::Token(t.to_string())); }
    Ok(match v.get("error").and_then(|e| e.as_str()) {
        Some("authorization_pending") => DevicePoll::Pending,
        Some("slow_down") => DevicePoll::SlowDown(v.get("interval").and_then(|i| i.as_u64()).unwrap_or(10)),
        Some("access_denied") => DevicePoll::Denied,
        Some("expired_token") => DevicePoll::Expired,
        other => return Err(GhError::Http { status: 200, message: format!("device flow error: {}", other.unwrap_or("unknown")) }),
    })
}
