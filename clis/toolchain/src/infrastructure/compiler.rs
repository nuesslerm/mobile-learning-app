//! The Rust compiler, driven through its build tool.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// What `mise.toml` calls the compiler, and the program that prints its version.
pub const TOOL: &str = "rust";
pub const PROGRAM: &str = "rustc";

pub const BUILD_TOOL: &str = "cargo";

fn cargo(verb: &str, manifest: &Path) -> Command {
    let mut command = Command::new(BUILD_TOOL);
    command.args([verb, "--locked", "--manifest-path"]).arg(manifest);
    command
}

/// A run of tests of the workspace of `manifest`; which package and tests follow as arguments.
pub fn test(manifest: &Path) -> Command {
    cargo("test", manifest)
}

/// An optimised build in the workspace of `manifest`; which package follows as arguments.
pub fn release(manifest: &Path) -> Command {
    let mut command = cargo("build", manifest);
    command.arg("--release");
    command
}

/// Compiles the test `suite` of `package` without running it: its executable, relative to `root` when `manifest` is.
pub fn test_executable(root: &Path, manifest: &Path, package: &str, suite: &str) -> Result<PathBuf, String> {
    let mut command = test(manifest);
    command.current_dir(root).args(["-p", package, "--test", suite, "--no-run", "--message-format=json"]);
    let output = waits::output(&mut command, Duration::from_secs(600)).map_err(|error| format!("cannot compile {package}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let messages = stdout.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    if !output.status.success() {
        let diagnostics = messages.filter_map(|message| message["message"]["rendered"].as_str().map(str::to_string)).collect::<Vec<_>>().join("\n");
        return Err(format!("the {suite} tests of {package} do not compile: {}\n{diagnostics}", String::from_utf8_lossy(&output.stderr)));
    }
    let built: Vec<_> = messages
        .filter(|message| message["reason"] == "compiler-artifact" && message["target"]["name"] == suite && message["profile"]["test"] == true)
        .filter_map(|message| message["executable"].as_str().map(PathBuf::from))
        .collect();
    match <[PathBuf; 1]>::try_from(built) {
        Ok([executable]) => Ok(executable),
        Err(found) => Err(format!("{package}: expected one {suite} executable, found {}", found.len())),
    }
}
