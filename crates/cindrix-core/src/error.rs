use serde::Serialize;
use serde_json::Value;

/// Error envelope returned to hosts. `message` is always redacted and safe to show.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct ApiError { pub kind: String, pub message: String, pub detail: Option<Value> }

impl ApiError {
    pub fn invalid(m: impl Into<String>) -> Self { ApiError { kind: "invalid".into(), message: m.into(), detail: None } }
    pub fn new(kind: &str, m: impl Into<String>) -> Self { ApiError { kind: kind.into(), message: m.into(), detail: None } }
}
fn from_tagged<E: Serialize + std::fmt::Display>(e: E) -> ApiError {
    let v = serde_json::to_value(&e).unwrap_or(Value::Null);
    ApiError { kind: v.get("kind").and_then(|k| k.as_str()).unwrap_or("error").to_string(), message: cindrix_git::redact(&e.to_string()), detail: v.get("detail").cloned() }
}
impl From<cindrix_git::GitError> for ApiError { fn from(e: cindrix_git::GitError) -> Self { from_tagged(e) } }
impl From<cindrix_github::GhError> for ApiError { fn from(e: cindrix_github::GhError) -> Self { from_tagged(e) } }
impl From<cindrix_store::StoreError> for ApiError { fn from(e: cindrix_store::StoreError) -> Self { ApiError::new("store", e.to_string()) } }
impl From<cindrix_credentials::CredError> for ApiError { fn from(e: cindrix_credentials::CredError) -> Self { ApiError::new("credentials", e.to_string()) } }
impl From<serde_json::Error> for ApiError { fn from(e: serde_json::Error) -> Self { ApiError::invalid(e.to_string()) } }
impl From<std::io::Error> for ApiError { fn from(e: std::io::Error) -> Self { ApiError::new("io", cindrix_git::redact(&e.to_string())) } }
