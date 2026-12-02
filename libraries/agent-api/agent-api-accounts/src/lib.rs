//! The `accounts` group of the agent API: the provider CLIs (Claude Code, Codex, opencode) the service runs, which of them hold a login, and how
//! one is signed in. Each provider keeps its login in a directory of its own on the service's volume and its CLI writes the tokens there itself,
//! so nothing in this group carries a token: a mapper sees a status, the address to open and the code to enter, never a credential.
//!
//! A login is an authentication session: `provider.auth.start` starts the CLI's login and names the session (`auth`); the session's prompt (an
//! address and a code) and its end arrive as `provider.auth.updated` events of `provider.auth.subscribe`; `provider.auth.respond` answers a flow
//! that asks the person to paste a code; `provider.auth.complete` waits for the end; `provider.auth.cancel` stops it.
//! Times are milliseconds, fields are snake_case. Provider names are the drivers' (`claudeAgent`, `codex`, `opencode`).

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
