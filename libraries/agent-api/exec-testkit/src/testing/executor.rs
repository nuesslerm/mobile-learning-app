//! The real executor as a test of what talks to it starts it: the `rca-exec` binary the test names (its own crate builds or locates it), serving a
//! git repository and attached to an rca service the way an operator attaches one (`rca-exec serve`). It is the only way a flow reaches the
//! workspace, so a file that exists in the repository was written by this process.
use crate::testing::repo::TempRepo;
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The variable the bearer is given in; `rca-exec serve` reads it by the name `--secret-env` gives.
const BEARER_ENV: &str = "RCA_EXEC_TESTKIT_BEARER";

/// How long the executor may take to attach.
const ATTACH_WAIT: Duration = Duration::from_secs(20);

/// A running `rca-exec serve`, stopped when dropped.
pub struct RcaExec {
    child: Child,
    lines: mpsc::Receiver<Value>,
}

impl RcaExec {
    /// Starts the executor `bin` for `workspace` on `repo`, attached to the rca service at `rca_url` (`http://host:port`) with `bearer`, and returns
    /// once it says it is attached. It runs git as the repository's tests do (no configuration of the machine) and knows nothing else of the
    /// environment but `PATH`.
    pub fn serve(bin: &Path, rca_url: &str, workspace: &str, repo: &TempRepo, bearer: &str) -> RcaExec {
        RcaExec::serve_with(bin, rca_url, workspace, repo, bearer, &[])
    }

    /// Like `serve`, with more flags for `rca-exec serve` (`--worktree-base <dir>`, `--browse-allow <dirs>`, `--executor <id>`).
    pub fn serve_with(bin: &Path, rca_url: &str, workspace: &str, repo: &TempRepo, bearer: &str, flags: &[&str]) -> RcaExec {
        RcaExec::serve_on(bin, rca_url, workspace, repo, bearer, flags, &std::env::var_os("PATH").unwrap_or_default())
    }

    /// Like `serve_with`, with the executor's `PATH` set (the fake `gh` and `glab` of `HostedClis::path`).
    pub fn serve_on(bin: &Path, rca_url: &str, workspace: &str, repo: &TempRepo, bearer: &str, flags: &[&str], path: &std::ffi::OsStr) -> RcaExec {
        RcaExec::serve_with_home(bin, rca_url, workspace, repo, bearer, flags, path, None)
    }

    /// Like `serve_on`, with the executor's `HOME` set to `home` (whose skills directories `skill_scan` then reads).
    #[allow(clippy::too_many_arguments)]
    pub fn serve_with_home(bin: &Path, rca_url: &str, workspace: &str, repo: &TempRepo, bearer: &str, flags: &[&str], path: &std::ffi::OsStr, home: Option<&Path>) -> RcaExec {
        RcaExec::serve_with_env(bin, rca_url, workspace, repo, bearer, flags, path, home, &[])
    }

    /// Like `serve_with_home`, with more environment variables for the executor (the credential a real agent CLI it runs reads).
    #[allow(clippy::too_many_arguments)]
    pub fn serve_with_env(bin: &Path, rca_url: &str, workspace: &str, repo: &TempRepo, bearer: &str, flags: &[&str], path: &std::ffi::OsStr, home: Option<&Path>, env: &[(String, String)]) -> RcaExec {
        let mut child = Command::new(bin)
            .args(["serve", "--rca-url", rca_url, "--workspace", workspace, "--root"])
            .arg(repo.path())
            .args(["--secret-env", BEARER_ENV])
            .args(flags)
            .env_clear()
            .envs(std::env::vars_os().filter(|(name, _)| name == "WF_PERFORMANCE_ENDPOINT" || name == "WF_PERFORMANCE_FIXTURE"))
            .envs(repo.git_env())
            .env("PATH", path)
            .envs(home.map(|h| ("HOME", h)))
            .envs(env.iter().map(|(k, v)| (k, v)))
            .env(BEARER_ENV, bearer)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("rca-exec starts");
        let stdout = child.stdout.take().expect("rca-exec has a stdout");
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(value) = serde_json::from_str::<Value>(&line) {
                    if tx.send(value).is_err() {
                        return;
                    }
                }
            }
        });
        let executor = RcaExec { child, lines };
        let first = executor.lines.recv_timeout(ATTACH_WAIT).unwrap_or_else(|e| panic!("rca-exec did not say it attached to {rca_url}: {e}"));
        assert_eq!((first["ok"].clone(), first["event"].clone()), (Value::Bool(true), Value::String("attached".into())), "rca-exec did not attach to {rca_url}: {first}");
        executor
    }

    /// Whether the process is still running.
    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for RcaExec {
    fn drop(&mut self) {
        crate::stop_fixture(&mut self.child, "-USR1");
    }
}
