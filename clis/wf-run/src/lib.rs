//! `wf run`: the one way to build, check and test a package. What exists, what already passed and how a target is started belong to the build
//! engine behind `Engine`; this crate decides which targets are wanted and says why.

mod domain;
mod infrastructure;

pub use domain::{declared, Deployment, Engine, Graph, Kind, Outcome, Reader, Request, Saved, Target};
pub use infrastructure::engine::open;
pub use infrastructure::engine_output as output;
pub use infrastructure::help_table::HELP;

/// What the thin binary mounts.
pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("run", run)];

pub fn run(args: &[String]) -> Option<i32> {
    infrastructure::command::run(args)
}

/// Runs what a commit of `files` waits for. What the targets print is shown only when one fails.
pub fn before_commit(root: &std::path::Path, files: &[String]) -> Result<Vec<Outcome>, String> {
    infrastructure::commit::run(root, files)
}

/// Runs the targets a command needs before its own work. The error names those that failed.
pub fn prepare(root: &std::path::Path, request: Request<'_>) -> Result<(), String> {
    if request.ids.is_empty() {
        return Ok(());
    }
    let outcomes = open(root, request.ids.len()).run(request)?;
    let failed: Vec<&str> = outcomes.iter().filter(|o| !o.passed).map(|o| o.id.as_str()).collect();
    if failed.is_empty() { Ok(()) } else { Err(format!("{} failed", failed.join(", "))) }
}
