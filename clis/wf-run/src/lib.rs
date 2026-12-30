//! `wf run`: the one way to build, check and test a package. What exists, what already passed and how a target is started belong to the build
//! engine behind `Engine`; this crate decides which targets are wanted and says why.

mod domain;
mod infrastructure;

pub use domain::{declared, Deployment, Engine, Graph, Kind, Outcome, Reader, Request, Saved, Target};
pub use infrastructure::engine::open;
pub use infrastructure::help_table::HELP;

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("run", run)];

pub fn run(args: &[String]) -> Option<i32> {
    infrastructure::command::run(args)
}
