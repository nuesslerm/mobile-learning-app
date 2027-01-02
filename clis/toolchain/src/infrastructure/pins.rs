//! The tools `mise.toml` pins that the build engine puts in a task's hash, against what runs here: a run on other versions never shares a cache
//! entry with the pinned ones, so the build cache refuses its writes.
use super::{compiler, packages};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What runs the TypeScript code.
const RUNTIME: &str = "node";
/// The tools whose version is in every target's hash.
pub const HASHED: [&str; 2] = [RUNTIME, packages::TOOL];

/// One tool `mise.toml` pins, against the version installed here.
pub struct Pin {
    pub tool: &'static str,
    pub pinned: String,
    pub actual: String,
}

impl Pin {
    pub fn ok(&self) -> bool {
        !self.actual.is_empty() && (self.pinned == "latest" || self.actual == self.pinned || self.actual.starts_with(&format!("{}.", self.pinned)))
    }
}

/// The `[tools]` entries of `mise.toml` with a plain string version.
pub fn mise_pins(text: &str) -> Vec<(String, String)> {
    let mut in_tools = false;
    let mut pins = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_tools = line == "[tools]";
        } else if let (true, Some((key, value))) = (in_tools, line.split_once('=')) {
            if let Some(version) = value.trim().strip_prefix('"').and_then(|v| v.split_once('"')).map(|(v, _)| v) {
                pins.push((key.trim().to_string(), version.to_string()));
            }
        }
    }
    pins
}

/// The version `<bin> --version` prints: `v24.13.1`, `11.5.2` or `<name> 1.97.0 (...)`.
fn installed(root: &Path, bin: &str, path: Option<&OsStr>) -> String {
    let mut command = Command::new(bin);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let out = waits::output(command.arg("--version").current_dir(root).stdin(Stdio::null()).stderr(Stdio::null()), std::time::Duration::from_secs(600)).ok().filter(|o| o.status.success());
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let mut words = text.split_whitespace();
    let word = words.find(|word| word.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit()));
    word.unwrap_or_default().trim_start_matches('v').to_string()
}

/// The tools `mise.toml` pins that the build engine puts in a task's hash (those it pins), with what runs here.
pub fn pins(root: &Path) -> Vec<Pin> {
    measured(root, None)
}

/// The pins as a run through `wf` sees them: the same, with `pinned_path` first on `PATH`.
pub fn run_pins(root: &Path) -> Vec<Pin> {
    measured(root, pinned_path(root).as_deref())
}

fn measured(root: &Path, path: Option<&OsStr>) -> Vec<Pin> {
    let pinned = mise_pins(&std::fs::read_to_string(root.join("mise.toml")).unwrap_or_default());
    [(RUNTIME, RUNTIME), (packages::TOOL, packages::TOOL), (compiler::TOOL, compiler::PROGRAM)]
        .into_iter()
        .filter_map(|(tool, bin)| pinned.iter().find(|(k, _)| k == tool).map(|(_, version)| Pin { tool, pinned: version.clone(), actual: installed(root, bin, path) }))
        .collect()
}

/// `PATH` with the pinned runtime and package manager that `mise` has installed first, for a machine whose shell runs other versions; none when every tool already matches or `mise` cannot provide the pinned one. A missing pinned version is installed first.
/// The build engine hashes `node --version` into each target, so the target runs of `wf` use this to replay and write the same cache entries as CI.
pub fn pinned_path(root: &Path) -> Option<OsString> {
    let pinned = mise_pins(&std::fs::read_to_string(root.join("mise.toml")).unwrap_or_default());
    let dirs: Vec<PathBuf> = HASHED
        .into_iter()
        .filter_map(|tool| {
            let version = &pinned.iter().find(|(k, _)| k == tool)?.1;
            if (Pin { tool: "", pinned: version.clone(), actual: installed(root, tool, None) }).ok() {
                return None;
            }
            let spec = format!("{tool}@{version}");
            let where_ = || waits::output(Command::new("mise").args(["where", &spec]).current_dir(root).stdin(Stdio::null()).stderr(Stdio::null()), std::time::Duration::from_secs(120)).ok().filter(|o| o.status.success());
            // Install the pinned version when mise lacks it (a `where` of a missing one fails), then ask again.
            let out = where_().or_else(|| waits::status(Command::new("mise").args(["install", "-y", &spec]).current_dir(root).stdin(Stdio::null()).stdout(Stdio::null()), std::time::Duration::from_secs(120)).ok().filter(|s| s.success()).and_then(|_| where_()))?;
            let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("bin");
            dir.is_dir().then_some(dir)
        })
        .collect();
    (!dirs.is_empty()).then(|| prefixed(dirs, std::env::var_os("PATH").unwrap_or_default()))
}

fn prefixed(dirs: Vec<PathBuf>, path: OsString) -> OsString {
    let rest: Vec<PathBuf> = std::env::split_paths(&path).collect();
    std::env::join_paths(dirs.into_iter().chain(rest)).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_pinned_dirs_when_prefixed_then_they_come_first_and_the_old_path_follows() {
        let joined = prefixed(vec![PathBuf::from("/pinned/bin")], OsString::from("/a:/b"));
        let parts: Vec<PathBuf> = std::env::split_paths(&joined).collect();
        assert_eq!(parts, vec![PathBuf::from("/pinned/bin"), PathBuf::from("/a"), PathBuf::from("/b")]);
    }
}
