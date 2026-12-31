//! `rca-exec` (`wf exec`): the executor of `docs/solutions/architecture/rca-client-parts.md`. It runs at a workspace, connects out to the rca service
//! (`GET /exec/v2/executors?workspace=<id>`) and performs every action a model takes there. `domain` holds the executor port and the mapping
//! of a wire request onto it, `adapters` implement it on the local disk and carry it over the channel, `verbs` is the command line and the
//! one place that wires them.
pub mod domain;
pub mod infrastructure;


use infrastructure::verbs;
pub use infrastructure::help_table::HELP;

/// What the thin binary mounts: `rca-exec exec serve` and, as the binary's own spelling, `rca-exec serve`.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[
    ("exec", verbs::run),
    ("serve", verbs::serve_alone),
    ("status", verbs::status),
    ("stop", verbs::stop),
];

pub use infrastructure::verbs::run;

pub use domain::{hosted};
