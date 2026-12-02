//! `wf ship` (build and push images, promote a tag, publish the app as an EAS Update) and `wf vm` (BetterStack logs and the tailnet's
//! devices and auth key). A change here reruns `wf` only.
mod domain;
mod infrastructure;

use infrastructure::tailscale;
use infrastructure::vm_logs;
pub use infrastructure::help_table::HELP;
pub use infrastructure::ship::run;

/// What the thin binary mounts: `ship`, `ci` (`ci plan legs`), `check` (`--deployed` and `--health`), `vm`, and `secret`, which the health report runs again
/// through the executable.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("ship", run), ("vm", run_vm), ("secret", secrets::run), ("ci", pipeline::ci)];

fn words(parts: &[&str], rest: &[String]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).chain(rest.iter().cloned()).collect()
}

/// `wf vm`: the words after `vm`.
pub fn run_vm(rest: &[String]) -> Option<i32> {
    let (sub, tail) = rest.split_first()?;
    match sub.as_str() {
        "logs" => vm_logs::run(tail),
        "net" => net(tail),
        _ => None,
    }
}

/// `vm net`: the tailnet.
fn net(rest: &[String]) -> Option<i32> {
    let (sub, tail) = rest.split_first()?;
    match (sub.as_str(), tail.split_first()) {
        ("up", _) => tailscale::run(rest),
        ("auth-key", Some((verb, more))) if verb == "status" => tailscale::run(&words(&["auth-key-status"], more)),
        // Any other action reaches the handler, which names the one it supports.
        ("auth-key", Some(_)) => tailscale::run(rest),
        ("device", _) => tailscale::run(&words(&["devices"], tail)),
        ("resolve", _) => wf_tailnet::tailnet_resolve::run(tail),
        _ => None,
    }
}

pub use infrastructure::{ship_eas};
