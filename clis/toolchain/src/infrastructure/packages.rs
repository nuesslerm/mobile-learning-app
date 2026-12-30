//! The package manager of the TypeScript workspace.
use crate::domain::packages_lock;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// What `mise.toml` calls the package manager.
pub const TOOL: &str = "pnpm";
/// What the workspace's packages resolved to.
pub const LOCK_FILE: &str = "pnpm-lock.yaml";
/// Which folders are packages of the workspace.
pub const WORKSPACE_FILE: &str = "pnpm-workspace.yaml";

fn manager(dir: &Path) -> Command {
    let mut command = Command::new(TOOL);
    command.current_dir(dir);
    command
}

/// Runs what is installed as it is, without the check whether that is current.
fn as_installed(dir: &Path) -> Command {
    let mut command = manager(dir);
    command.arg("--config.verify-deps-before-run=false");
    command
}

/// `program`, as installed for the package at `dir`; its arguments follow.
pub fn exec(dir: &Path, program: &str) -> Command {
    let mut command = manager(dir);
    command.args(["exec", program]);
    command
}

/// `exec` without the check whether what is installed is current.
pub fn exec_as_installed(dir: &Path, program: &str) -> Command {
    let mut command = as_installed(dir);
    command.args(["exec", program]);
    command
}

/// `program`, as installed for the workspace's package `name`; fails when there is no such package.
pub fn exec_of(root: &Path, name: &str, program: &str) -> Command {
    let mut command = manager(root);
    command.args(["--filter", name, "--fail-if-no-match", "exec", program]);
    command
}

/// The script `script` of the workspace's package `name`; its arguments follow.
pub fn script(root: &Path, name: &str, script: &str) -> Command {
    let mut command = manager(root);
    command.args(["--filter", name, "run", script]);
    command
}

/// `script` without the check whether what is installed is current.
pub fn script_as_installed(root: &Path, name: &str, script: &str) -> Command {
    let mut command = as_installed(root);
    command.args(["--filter", name, "run", script]);
    command
}

/// Installs what the lock file says; options that narrow it follow.
pub fn install(dir: &Path) -> Command {
    let mut command = manager(dir);
    command.args(["install", "--frozen-lockfile"]);
    command
}

/// The program of a published package (`name@version`) that the workspace does not install; its arguments follow.
pub fn published(name: &str) -> Command {
    let mut command = Command::new("npx");
    command.args(["-y", name]);
    command
}

/// The workspace's packages that changed since the commit `sha`, and those that depend on them. A change to only the files `ignored` matches does not count.
/// The manager's own check for another version to switch to is off: the installed one is the pinned one, and the check is 0.4 s of every call.
pub fn changed_since(root: &Path, sha: &str, ignored: &[&str]) -> Result<Vec<String>, String> {
    let mut command = manager(root);
    command
        .env("npm_config_manage_package_manager_versions", "false")
        .args(["--filter".to_string(), format!("...[{sha}]")])
        .args(ignored.iter().map(|pattern| format!("--changed-files-ignore-pattern={pattern}")))
        .args(["list", "--depth", "-1", "--json"])
        .stdin(Stdio::null());
    let out = waits::output(&mut command, Duration::from_secs(600)).map_err(|e| format!("cannot run {TOOL}: {e}"))?;
    let (text, errors) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // one that fails prints an error object (or nothing) and must never read as "nothing changed"
    let clip = |s: &str| s.trim().chars().take(200).collect::<String>();
    if !out.status.success() {
        let said = if text.trim().is_empty() { clip(&errors) } else { clip(&text) };
        return Err(format!("{TOOL} exited {} listing the packages changed since {sha}: {said}", out.status.code().map_or("on a signal".to_string(), |c| c.to_string())));
    }
    let listed: Value = serde_json::from_str(if text.trim().is_empty() { "[]" } else { &text }).map_err(|e| format!("{TOOL} list printed unreadable JSON: {e}"))?;
    let packages = listed.as_array().ok_or_else(|| format!("{TOOL} list printed no package list: {}", clip(&text)))?;
    Ok(packages.iter().filter_map(|p| p["name"].as_str().map(str::to_string)).collect())
}

/// The packages the one at `importer` reaches whose resolved version (peers and patches included) changed between the commit `sha` and HEAD.
pub fn moved_since(root: &Path, sha: &str, importer: &str) -> Result<Vec<String>, String> {
    let locked = |rev: &str| -> Result<BTreeSet<String>, String> {
        let mut git = Command::new("git");
        git.args(["show", &format!("{rev}:{LOCK_FILE}")]).current_dir(root).stderr(Stdio::null());
        let out = waits::output(&mut git, Duration::from_secs(600)).map_err(|e| format!("cannot run git: {e}"))?;
        if !out.status.success() {
            return Ok(BTreeSet::new());
        }
        packages_lock::closure(&String::from_utf8_lossy(&out.stdout), importer).map_err(|e| format!("{LOCK_FILE} at {rev}: {e}"))
    };
    Ok(packages_lock::moved(&locked(sha)?, &locked("HEAD")?))
}
