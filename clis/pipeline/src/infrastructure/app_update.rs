//! Whether the EAS Update published from a commit still carries the app at HEAD: its package graph and the locked packages it reaches.
use std::path::Path;
use std::process::{Command, Stdio};
use toolchain::packages::{self, LOCK_FILE, WORKSPACE_FILE};

const APP_PACKAGE: &str = "mla-tamagui";
const APP_DIR: &str = "frontend/mla-tamagui";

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

/// Why the update published from `sha` is behind HEAD of the repository at `dir` (the working directory without one): empty when it is not.
pub fn app_changed_since(sha: &str, dir: Option<&Path>) -> Result<Vec<String>, String> {
    if !git_ok(dir, &["cat-file", "-e", &format!("{sha}^{{commit}}")]) {
        return Ok(vec![format!("its commit {sha} is not in this checkout")]);
    }
    let mut why = Vec::new();
    if packages::changed_since(dir.unwrap_or(Path::new(".")), sha, NOT_SHIPPED)?.iter().any(|package| package == APP_PACKAGE) {
        why.push(format!("{APP_PACKAGE} changed since {sha}"));
    }
    let out = waits::output(in_repo("git", dir).args(["diff", "--name-only", sha, "HEAD", "--", WORKSPACE_FILE, LOCK_FILE]).stdin(Stdio::null()), std::time::Duration::from_secs(300)).map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git diff {sha} HEAD failed: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>()));
    }
    let changed = String::from_utf8_lossy(&out.stdout);
    if changed.lines().any(|file| file == WORKSPACE_FILE) {
        why.push(format!("{WORKSPACE_FILE} changed"));
    }
    if changed.lines().any(|file| file == LOCK_FILE) {
        let moved = packages::moved_since(dir.unwrap_or(Path::new(".")), sha, APP_DIR)?;
        if !moved.is_empty() {
            let shown: Vec<&str> = moved.iter().take(5).map(String::as_str).collect();
            why.push(format!("{} of its locked dependencies moved: {}", moved.len(), shown.join(", ")));
        }
    }
    Ok(why)
}
