//! Cindrix Git engine: typed, host-independent wrapper over the installed native `git`.
//!
//! Design rules (see docs/ARCHITECTURE.md):
//! * Every invocation uses an argument array; no shell is ever involved.
//! * Credentials never appear in arguments; token auth uses an askpass helper + environment.
//! * Prompts are disabled (`GIT_TERMINAL_PROMPT=0`) so a command can never hang waiting for input.
//! * All output shown to callers is passed through [`redact`].
//! * Mutating operations on one repository are serialized by [`Repo`]'s lock.

mod branches;
mod clone;
mod conflicts;
mod diff;
mod error;
mod exec;
mod history;
mod ignore;
mod remote;
mod repo;
mod status;
mod sync;
mod tags;
mod validate;

pub use branches::*;
pub use conflicts::*;
pub use diff::*;
pub use error::*;
pub use exec::{hide_console, redact, Call, CancelToken, GitAuth, GitRunner, Output, DISCOVER_PROBES};
pub use history::*;
pub use ignore::*;
pub use remote::*;
pub use repo::*;
pub use status::*;
pub use sync::*;
pub use tags::*;
pub use validate::*;
