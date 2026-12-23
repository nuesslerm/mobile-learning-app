//! The buckets `wf` stores in: `wf cache` and the loopback shim that gives Nx the shared build cache, the pnpm store, the read and
//! write links of the verification-artifacts bucket, and the `refs/wf/state` ref that keeps small cross-run files in the repository. A change here reruns every crate that publishes, plans or ships.

mod domain;
mod infrastructure;

use infrastructure::state_verb;
pub use infrastructure::help_table::HELP;

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("cache", cache::run), ("bucket", bucket_run)];

pub fn bucket_run(args: &[String]) -> Option<i32> {
    serve::run(args).or_else(|| state_verb::run(args))
}

pub use domain::{ci_metric_catalog, job_name, runners_page};

pub use infrastructure::{artifacts, cache, cache_events, cache_runs, ci_db, ci_metrics, ci_store, eas_maps, frame_history, miss_reason, nx_gate, nx_store, nx_why, pins, runners_export, seal_filter, serve, state};
