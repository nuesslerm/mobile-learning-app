//! `wf mimic` (docs/plans/mimic/plan.md): record a pinned reference into cassettes, replay them against a candidate, diff two sets and
//! verify a set's freshness. The behaviour is `mimic-core`; `adapters` implement its ports over the disk, a child process and a closure,
//! `config` reads `mimic.toml`, `verbs` is the command line.
mod domain;
mod infrastructure;

pub use domain::proxy_shape;
pub use infrastructure::help_table::HELP;
pub use infrastructure::verbs::run;
pub use infrastructure::{adapters, child_env, config, leak_scan, provision, real_clis};

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("mimic", run)];
