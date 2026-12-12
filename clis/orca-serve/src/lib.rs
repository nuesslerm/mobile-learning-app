//! `orca-serve`: the Orca-compatible server. This crate is the composition root of the `orca-*` crates: `transport` is the WebSocket adapter
//! (handshake and authentication through `orca-crypto`, then the core's connection), `adapters` are the system implementations of the ports,
//! `wiring` builds the graph, `verbs` is the command line. Plan `docs/plans/rca-parity/plan.md` section 3.

pub mod infrastructure;

use infrastructure::verbs;
#[cfg(feature = "testing")]
pub mod testing;

pub use infrastructure::help_table::HELP;

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[
    ("orca-serve", verbs::run),
    ("serve", verbs::serve),
    ("pair", verbs::pair),
    ("api", verbs::api),
    ("status", verbs::status),
    ("stop", verbs::stop),
];

pub use infrastructure::{transport, wiring};
