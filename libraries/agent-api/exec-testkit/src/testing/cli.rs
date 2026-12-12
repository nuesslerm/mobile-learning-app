//! The scripted CLI as a test uses it: one program installed under the names `claude`, `codex` and `opencode` in a directory of its own, a
//! script for each, and the log of how each was started. The directory goes first on the `PATH` of the process under test, which starts
//! the program it would start for the real CLI.
use crate::testing::fakes::{resolve, Role};
use crate::testing::script::{app_server_log_file, claude_log_file, claude_turns_file, log_file, script_file, Invocation, Received, Script, PROGRAMS};
use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Names a prebuilt `scripted-cli` (the kit's `src/bin`) to install instead of this process's own fake.
pub const ENV_CLI: &str = "EXEC_TESTKIT_CLI";

pub struct ScriptedCli {
    dir: tempfile::TempDir,
}

/// The program, the one `EXEC_TESTKIT_CLI` names (a prebuilt `scripted-cli`) or else this process's own fake.
fn binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| resolve(std::env::var_os(ENV_CLI), ENV_CLI, Role::ScriptedCli))
}

/// A directory of its own with `binary` under each of `programs`. A hard link, so the program knows its directory from where it was started: in the
/// temporary directory, or beside the binary where that is on another file system. A copy is the last resort, and a copy another test thread's fork
/// still holds open for writing cannot be executed (`ETXTBSY`).
pub(crate) fn program_dir(prefix: &str, binary: &Path, programs: &[&str]) -> tempfile::TempDir {
    let linked = |dir: tempfile::TempDir| programs.iter().all(|program| std::fs::hard_link(binary, dir.path().join(program)).is_ok()).then_some(dir);
    let fresh = |at: Option<&Path>| match at {
        Some(at) => tempfile::Builder::new().prefix(prefix).tempdir_in(at).ok(),
        None => Some(tempfile::Builder::new().prefix(prefix).tempdir().expect("a directory for the scripted programs")),
    };
    if let Some(dir) = fresh(None).and_then(linked) {
        return dir;
    }
    if let Some(dir) = fresh(binary.parent()).and_then(linked) {
        return dir;
    }
    let dir = fresh(None).expect("a directory");
    for program in programs {
        let to = dir.path().join(program);
        std::fs::copy(binary, &to).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
    }
    dir
}

impl ScriptedCli {
    /// A directory of its own with the program under each name (`program_dir`).
    pub fn install() -> ScriptedCli {
        ScriptedCli { dir: program_dir("scripted-cli-", binary(), &PROGRAMS) }
    }

    pub fn dir(&self) -> &Path {
        self.dir.path()
    }

    /// A `PATH` that finds the scripted programs before any other.
    pub fn path(&self) -> OsString {
        let mut paths = vec![self.dir().to_path_buf()];
        paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        std::env::join_paths(paths).expect("a PATH")
    }

    /// What `program` does from its next start on, and from the start of its log: earlier starts are forgotten.
    pub fn script(&self, program: &str, script: &Script) {
        assert!(PROGRAMS.contains(&program), "{program} is not one of {PROGRAMS:?}");
        let _ = std::fs::remove_file(self.dir().join(log_file(program)));
        let _ = std::fs::remove_file(self.dir().join(app_server_log_file(program)));
        let _ = std::fs::remove_file(self.dir().join(format!("{program}.app-server.starts")));
        let _ = std::fs::remove_file(self.dir().join(claude_log_file(program)));
        let _ = std::fs::remove_file(self.dir().join(claude_turns_file(program)));
        // the sessions stay: they are the server's database, which a new script does not clear
        for file in [crate::testing::opencode_live::http_log_file(program), crate::testing::opencode_live::password_file(program), format!("{program}.serve-turns")] {
            let _ = std::fs::remove_file(self.dir().join(file));
        }
        let path = self.dir().join(script_file(program));
        std::fs::write(&path, serde_json::to_string_pretty(script).expect("a script is JSON")).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }

    /// Every message the scripted app-server of `program` was sent since its script was set, oldest first, with the start it was sent to and that
    /// process's id: a process that went on across turns shows one id, a restart another.
    pub fn app_server_log(&self, program: &str) -> Vec<Received> {
        let path = self.dir().join(app_server_log_file(program));
        let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
        text.lines().map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {line}: {e}", path.display()))).collect()
    }

    /// Every message the live scripted `claude` was sent since its script was set, oldest first, with the start it was sent to and that process's id.
    pub fn claude_log(&self, program: &str) -> Vec<Received> {
        let path = self.dir().join(claude_log_file(program));
        let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
        text.lines().map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {line}: {e}", path.display()))).collect()
    }

    /// The text of every message of the person the live scripted `claude` was sent since its script was set, oldest first: what its turns were asked.
    pub fn claude_prompts(&self, program: &str) -> Vec<String> {
        self.claude_log(program).into_iter().filter(|r| r.message["type"] == "user").map(|r| r.message["message"]["content"][0]["text"].as_str().unwrap_or_default().to_string()).collect()
    }

    /// Every request the scripted `opencode serve` received since its script was set, oldest first, as `{start, method, path, body, authorized}`: the
    /// credential itself is never in it.
    pub fn opencode_requests(&self, program: &str) -> Vec<Value> {
        let path = self.dir().join(crate::testing::opencode_live::http_log_file(program));
        let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
        text.lines().map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {line}: {e}", path.display()))).collect()
    }

    /// The password the last start of the scripted `opencode serve` was given: what must be found nowhere the service or a client can read.
    pub fn opencode_password(&self, program: &str) -> Option<String> {
        std::fs::read_to_string(self.dir().join(crate::testing::opencode_live::password_file(program))).ok()
    }

    /// The process id of the last start of the scripted `opencode serve`.
    pub fn opencode_pid(&self, program: &str) -> Option<u32> {
        std::fs::read_to_string(self.dir().join(crate::testing::opencode_live::pid_file(program))).ok()?.trim().parse().ok()
    }

    /// Every start of `program` since its script was set, oldest first.
    pub fn invocations(&self, program: &str) -> Vec<Invocation> {
        let path = self.dir().join(log_file(program));
        let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
        text.lines().map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {line}: {e}", path.display()))).collect()
    }
}
