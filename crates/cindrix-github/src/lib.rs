//! GitHub REST client. Blocking by design (the host runs calls on worker threads), host-independent.
//! Tokens are only ever sent in the `Authorization` header to the configured API host and are never
//! logged. Redirects are followed manually so the token is not forwarded to storage hosts.

mod actions;
mod auth;
mod client;
mod error;
mod releases;
mod repos;

pub use actions::*;
pub use auth::*;
pub use client::*;
pub use error::*;
pub use releases::*;
pub use repos::*;
