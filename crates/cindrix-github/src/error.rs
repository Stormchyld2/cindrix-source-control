use serde::Serialize;

#[derive(Debug, thiserror::Error, Serialize, Clone, PartialEq, Eq)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum GhError {
    #[error("Not connected to GitHub")]
    NotConnected,
    #[error("GitHub rejected the credentials (expired or revoked). Reconnect in Settings.")]
    Unauthorized,
    #[error("GitHub denied this action: {0}")]
    Forbidden(String),
    #[error("GitHub rate limit reached; resets at unix time {reset}")]
    RateLimited { reset: u64 },
    #[error("Not found, or this account cannot access it: {0}")]
    NotFound(String),
    #[error("Cannot reach GitHub (offline or network failure): {0}")]
    Offline(String),
    #[error("GitHub rejected the request: {0}")]
    Validation(String),
    #[error("Unexpected GitHub response (HTTP {status}): {message}")]
    Http { status: u16, message: String },
    #[error("Invalid input: {0}")]
    Invalid(String),
    #[error("Local file error: {0}")]
    Io(String),
}
pub type Result<T> = std::result::Result<T, GhError>;
impl From<std::io::Error> for GhError { fn from(e: std::io::Error) -> Self { GhError::Io(e.to_string()) } }
