mod domain;
mod infrastructure;
pub use infrastructure::{help_table::HELP, install, run};
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("fixtures", run)];
