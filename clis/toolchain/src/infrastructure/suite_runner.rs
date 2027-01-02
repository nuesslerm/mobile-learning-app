//! The TypeScript test runner.
use super::packages;
use std::path::Path;
use std::process::Command;

const RUNNER: &str = "vitest";

/// Whether the file `name` configures the runner, or is part of its set-up.
pub fn configures(name: &str) -> bool {
    name.starts_with(RUNNER)
}

fn flow(mut command: Command, files: &[&str]) -> Command {
    command.args(["run", "--config", "vitest.flow.config.ts", "--configLoader", "runner"]).args(files);
    if files.is_empty() {
        command.arg("--passWithNoTests");
    }
    command
}

/// The flow tests of the package at `dir`: those of `files`, or all of them.
pub fn flow_in(dir: &Path, files: &[&str]) -> Command {
    flow(packages::exec(dir, RUNNER), files)
}

/// The flow tests of the workspace's package `name`: those of `files`, or all of them.
pub fn flow_of(root: &Path, name: &str, files: &[&str]) -> Command {
    flow(packages::exec_of(root, name, RUNNER), files)
}
