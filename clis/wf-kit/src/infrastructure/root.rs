use std::path::PathBuf;
use std::process::Command;

/// The git top level of the working directory, else the working directory itself.
pub fn repo_root() -> PathBuf {
    waits::output(Command::new("git")
        .args(["rev-parse", "--show-toplevel"]), std::time::Duration::from_secs(300))
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}
