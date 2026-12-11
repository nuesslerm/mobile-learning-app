//! `wf t3`: the T3-compatible server (`serve`) and its pairing codes (`pair`). This crate is the composition root of the
//! `t3-*` crates: `adapters` are the system implementations of the core's ports, `wiring` builds the graph, `verbs` is the
//! command line. Plan `docs/plans/t3-parity/plan.md`, wire `docs/plans/t3-parity/protocol.md`.

pub mod infrastructure;

use infrastructure::verbs;
#[cfg(feature = "testing")]
pub mod testing;

pub use infrastructure::help_table::HELP;

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[
    ("t3", verbs::run),
    ("status", verbs::status),
    ("stop", verbs::stop),
];

pub use infrastructure::verbs::run;

pub use infrastructure::{wiring};
