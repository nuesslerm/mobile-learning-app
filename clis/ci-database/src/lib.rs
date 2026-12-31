//! What CI remembers: the CI database and what is measured into it, and the `refs/wf/state` ref that keeps it and other small cross-run files in
//! the repository. A change here reruns every crate that publishes, plans or ships.
mod domain;
mod infrastructure;

pub use domain::{ci_metric_catalog, job_name};
pub use infrastructure::help_table::HELP;
pub use infrastructure::{artifacts, ci_db, ci_metrics, ci_store, eas_maps, frame_history, run_pages, seal_filter, state, state_verb};

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("bucket", state_verb::run)];
