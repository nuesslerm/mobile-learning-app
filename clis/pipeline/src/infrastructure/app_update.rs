//! Whether the EAS Update published from a commit still carries the app at HEAD: its pnpm package graph and the locked packages it reaches.
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Stdio};

const APP_PACKAGE: &str = "mla-tamagui";
const APP_DIR: &str = "frontend/mla-tamagui";
const WORKSPACE: &str = "pnpm-workspace.yaml";
const LOCKFILE: &str = "pnpm-lock.yaml";

/// A command run in the repository at `dir` (the working directory without one).
fn in_repo(program: &str, dir: Option<&Path>) -> Command {
    let mut cmd = Command::new(program);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    cmd
}

fn git_ok(dir: Option<&Path>, args: &[&str]) -> bool {
    waits::status(in_repo("git", dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null()), std::time::Duration::from_secs(300))
        .is_ok_and(|s| s.success())
}

/// Files no update holds: a change to only these leaves its package unchanged.
const NOT_SHIPPED: &[&str] = &["**/__tests__/**", "**/*.test.*", "**/*.md"];

/// Packages changed since `sha` and the packages that depend on them (pnpm's `...[sha]`). pnpm runs without its check for another version to
/// switch to (`manage-package-manager-versions`): the one installed is the pinned one, and the check is 0.4 s of every call.
fn affected_since(dir: Option<&Path>, sha: &str) -> Result<Vec<String>, String> {
    let ignore = NOT_SHIPPED.iter().map(|p| format!("--changed-files-ignore-pattern={p}"));
    let out = waits::output(in_repo("pnpm", dir)
        .env("npm_config_manage_package_manager_versions", "false")
        .args(["--filter".to_string(), format!("...[{sha}]")])
        .args(ignore)
        .args(["list", "--depth", "-1", "--json"])
        .stdin(Stdio::null()), std::time::Duration::from_secs(600))
        .map_err(|e| format!("cannot run pnpm: {e}"))?;
    let (text, errors) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // a pnpm that fails prints an error object (or nothing) and must never read as "nothing changed"
    let clip = |s: &str| s.trim().chars().take(200).collect::<String>();
    if !out.status.success() {
        let said = if text.trim().is_empty() { clip(&errors) } else { clip(&text) };
        return Err(format!("pnpm exited {} listing the packages changed since {sha}: {said}", out.status.code().map_or("on a signal".to_string(), |c| c.to_string())));
    }
    let listed: Value = serde_json::from_str(if text.trim().is_empty() { "[]" } else { &text }).map_err(|e| format!("pnpm list printed unreadable JSON: {e}"))?;
    let Some(packages) = listed.as_array() else { return Err(format!("pnpm list printed no package list: {}", clip(&text))) };
    Ok(packages.iter().filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string)).collect())
}

/// Why the update published from `sha` is behind HEAD of the repository at `dir` (the working directory without one): empty when it is not.
pub fn app_changed_since(sha: &str, dir: Option<&Path>) -> Result<Vec<String>, String> {
    if !git_ok(dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]) {
        return Ok(vec![format!("its commit {sha} is not in this checkout")]);
    }
    let mut why = Vec::new();
    if affected_since(dir, sha)?.iter().any(|package| package == APP_PACKAGE) {
        why.push(format!("{APP_PACKAGE} changed since {sha}"));
    }
    let out = waits::output(in_repo("git", dir).args(["diff", "--name-only", sha, "HEAD", "--", WORKSPACE, LOCKFILE]).stdin(Stdio::null()), std::time::Duration::from_secs(300)).map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git diff {sha} HEAD failed: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>()));
    }
    let changed = String::from_utf8_lossy(&out.stdout);
    if changed.lines().any(|file| file == WORKSPACE) {
        why.push(format!("{WORKSPACE} changed"));
    }
    if changed.lines().any(|file| file == LOCKFILE) {
        let moved = super::lock_closure::pnpm_changed(dir, sha, APP_DIR)?;
        if !moved.is_empty() {
            let shown: Vec<&str> = moved.iter().take(5).map(String::as_str).collect();
            why.push(format!("{} of its locked dependencies moved: {}", moved.len(), shown.join(", ")));
        }
    }
    Ok(why)
}
