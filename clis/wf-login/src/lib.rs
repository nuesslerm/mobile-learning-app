//! `wf secret login`: logging a tool in here, handing a browser on this machine to a person (`show`), the capture verbs that drive the
//! shared desktop's listener, and the listener itself (`wf secret login listener`), which the login-browser image builds alone as
//! `vnc-auth-listener`. A change reruns the crates above it, `wf` and `wf-design`, and ships the desktop's deploy leg.

mod infrastructure;

use infrastructure::auth;
pub use infrastructure::help_table::HELP;
pub use infrastructure::vnc::{run_listener, show::{show, Shown, LINK_LIFE}, Frame, Input, Screen, NO_BROWSER};

/// What the thin binary mounts: `wf secret login`, the only part of `secret` this crate serves.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("secret", secret)];

fn secret(rest: &[String]) -> Option<i32> {
    match rest.split_first() {
        Some((sub, tail)) if sub == "login" => run(tail),
        _ => None,
    }
}

/// `secret login <tool> [--copy]`, and the session verbs of the capture flow: the words after `login`.
pub fn run(rest: &[String]) -> Option<i32> {
    if matches!(rest.first().map(String::as_str), Some("list" | "show" | "capture" | "done" | "launch-url" | "listener")) {
        return auth::run(rest);
    }
    if rest.iter().any(|a| a == "--remote") {
        eprintln!("wf: --remote was removed: `wf secret login <tool>` logs in by the tool's own link (add --vnc for the shared desktop's browser, --copy to also copy the credential to this machine)");
        return Some(2);
    }
    let args: Vec<String> = std::iter::once("login".to_string()).chain(rest.iter().cloned()).collect();
    auth::run(&args)
}
