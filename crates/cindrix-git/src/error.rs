use serde::Serialize;

/// Typed failure surfaced to hosts. `Display` text is always redacted.
#[derive(Debug, thiserror::Error, Serialize, Clone, PartialEq, Eq)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum GitError {
    #[error("Git is not installed or could not be started: {0}")]
    GitMissing(String),
    #[error("Not a Git repository: {0}")]
    NotARepository(String),
    #[error("Invalid input: {0}")]
    Invalid(String),
    #[error("Destination is not empty: {0}")]
    DestinationNotEmpty(String),
    #[error("Nothing is staged to commit")]
    NothingStaged,
    #[error("Git identity (user.name / user.email) is not configured")]
    IdentityMissing,
    #[error("A Git hook rejected the operation: {0}")]
    HookFailed(String),
    #[error("Authentication failed: {0}")]
    AuthFailed(String),
    #[error("Network failure: {0}")]
    Network(String),
    #[error("You appear to be offline: {0}")]
    Offline(String),
    #[error("The token or account is not allowed to do this: {0}")]
    InsufficientPermissions(String),
    #[error("The repository could not be accessed with these credentials: {0}")]
    RepoAccess(String),
    #[error("The branch is protected on the remote: {0}")]
    BranchProtected(String),
    #[error("The remote rejected the update: {0}")]
    RemoteRejected(String),
    #[error("Push rejected because the remote has work you do not have: {0}")]
    PushRejected(String),
    #[error("Remote '{name}' already points to a different URL ({existing}); it was not changed")]
    RemoteExists { name: String, existing: String },
    #[error("Working tree has local changes that would be overwritten: {0}")]
    DirtyWorkingTree(String),
    #[error("Merge or pull stopped with conflicts in {} file(s)", .0.len())]
    Conflicts(Vec<String>),
    #[error("The operation was cancelled")]
    Cancelled,
    #[error("The operation timed out after {0} seconds")]
    Timeout(u64),
    #[error("Confirmation is required for this destructive operation: {0}")]
    ConfirmationRequired(String),
    #[error("Git failed (exit {code}): {message}")]
    Failed { code: i32, message: String },
    #[error("I/O error: {0}")]
    Io(String),
}

pub type Result<T> = std::result::Result<T, GitError>;

impl From<std::io::Error> for GitError {
    fn from(e: std::io::Error) -> Self {
        GitError::Io(crate::exec::redact(&e.to_string()))
    }
}
