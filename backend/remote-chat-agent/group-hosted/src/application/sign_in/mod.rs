//! The provider sign-in of the machine that runs a workspace's executor. Every use case first asks for that executor, so a missing one is the one
//! refusal whichever method asked.
mod cancel_sign_in;
mod check_access;
mod discover_providers;
mod start_sign_in;
mod wait_for_sign_in;

use super::refusal::{refuse, Refused};
use agent_api_proto::{code, text};
use serde_json::Value;

pub use cancel_sign_in::{CancelSignIn, CancelSignInHandler};
pub use check_access::{CheckAccess, CheckAccessHandler};
pub use discover_providers::{DiscoverProviders, DiscoverProvidersHandler};
pub use start_sign_in::{StartSignIn, StartSignInHandler};
pub use wait_for_sign_in::{WaitForSignIn, WaitForSignInHandler};

pub(crate) const PROVIDERS: [&str; 2] = ["github", "gitlab"];

pub(crate) fn provider(params: &Value) -> Result<&str, Refused> {
    match text(params, "provider") {
        Some(p) if PROVIDERS.contains(&p) => Ok(p),
        _ => Err(refuse(code::INVALID_PARAMS, "provider must be github or gitlab")),
    }
}

pub(crate) fn flow(params: &Value) -> Result<&str, Refused> {
    text(params, "flow").ok_or_else(|| refuse(code::INVALID_PARAMS, "flow is required"))
}
