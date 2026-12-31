//! What `wf` mounts: the one noun of this crate.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("design", crate::infrastructure::figma::run)];
