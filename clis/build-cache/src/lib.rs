//! The shared build cache: `wf cache`, the loopback servers that give the build engine and the compiler the blob stores, and `wf bucket serve`,
//! which serves a directory as one. What a run did against it goes to the CI database (`clis/ci-database`).
mod infrastructure;

pub use infrastructure::help_table::HELP;
pub use infrastructure::{cache, cache_events, cache_runs, serve};

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("cache", cache::run), ("bucket", serve::run)];
