//! Application service: the single, host-independent operation surface used by the standalone
//! Tauri shell, the dev/e2e server and (later) the Codex host. Everything here is plain Rust and JSON.

mod args;
mod error;
mod ops_actions;
mod ops_app;
mod deps;
pub mod extensions;
mod ops_dev;
pub mod toolchain;
mod ops_fs;
mod ops_proc;
mod pty;
pub mod process;
mod ops_repo;
mod service;
mod summary;

pub use args::Args;
pub use error::ApiError;
pub use service::{askpass_response, Service, ServiceConfig};
