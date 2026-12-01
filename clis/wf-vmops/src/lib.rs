//! The tailnet as every other `wf` crate reaches it (the SOCKS route, the name resolver), BetterStack reads, and what the services are. A
//! change reruns every crate that talks to it.
pub mod betterstack;
mod help_table;
pub mod services;
pub mod tailnet_resolve;
#[cfg(feature = "testing")]
pub mod testing;
pub mod vmops;

pub use help_table::HELP;

/// What the thin binary mounts: `wf vm net resolve`.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("vm", run_vm)];

/// `wf vm net resolve <name>...`: the words after `vm`.
fn run_vm(rest: &[String]) -> Option<i32> {
    match rest.split_first()? {
        (noun, tail) if noun == "net" => match tail.split_first()? {
            (verb, names) if verb == "resolve" => tailnet_resolve::run(names),
            _ => None,
        },
        _ => None,
    }
}
