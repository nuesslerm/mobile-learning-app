//! Nx as the pre-commit gate drives it: `run-many` replays a task whose inputs hash the same as an earlier pass and runs the rest.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The workspace's own `nx` (`node_modules/.bin/nx`); `WF_NX_BIN` stands in for it in tests.
pub fn bin(root: &Path) -> Result<PathBuf, String> {
    if let Some(b) = std::env::var_os("WF_NX_BIN").filter(|b| !b.is_empty()) {
        return Ok(PathBuf::from(b));
    }
    let nx = root.join("node_modules/.bin/nx");
    if nx.is_file() { Ok(nx) } else { Err(format!("no nx at {}: the workspace is not installed", nx.display())) }
}

pub(crate) fn project_graph_output(root: &Path) -> Result<String, String> {
    let mut command = Command::new(bin(root)?);
    command.args(["graph", "--print"]).current_dir(root).env("NX_DAEMON", "false").stdin(Stdio::null());
    let output = waits::output(&mut command, std::time::Duration::from_secs(600)).map_err(|why| why.to_string())?;
    // Nx can exit zero after a graph error. Its delayed non-interactive spinner also writes to stderr.
    static PROGRESS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?m)^(?:(?:Creating project graph (?:nodes|dependencies)|Creating project metadata) with (?:[0-9]+ plugins(?:\r?\n  - \S+)+|\S+)|Waiting for graph construction in another process to complete)\r?$").expect("Nx graph progress pattern")
    });
    let stderr = String::from_utf8_lossy(&output.stderr);
    let diagnostics = PROGRESS.replace_all(&stderr, "");
    if !output.status.success() || !diagnostics.trim().is_empty() {
        return Err(format!("nx graph --print: {}: {}", output.status, diagnostics.trim()));
    }
    String::from_utf8(output.stdout).map_err(|why| format!("nx graph printed invalid UTF-8: {why}"))
}

/// `env` is what the shim gives Nx (`cache::Shim::env`), empty for a run on the local cache alone.
fn command(nx: &Path, root: &Path, target: &str, projects: &[String], parallel: usize, env: &[(&str, String)]) -> Command {
    let mut cmd = Command::new(nx);
    cmd.args(["run-many", "-t", target, "-p", &projects.join(","), &format!("--parallel={parallel}"), "--outputStyle=stream"])
        .current_dir(root)
        .env("NX_DAEMON", "false")
        .env("NX_NO_CLOUD", "true")
        .env("NX_TUI", "false")
        // In a plugin worker, what a plugin writes to stderr before it throws can be lost when Nx exits, and `run-many` prints only
        // "Failed to process project graph"; in process, the reason (a misspelled flow `uses`, say) always reaches the log.
        .env("NX_ISOLATE_PLUGINS", "false")
        .stdin(Stdio::null());
    // `WF_NX_TRACE=1`: Nx says what it does between the banner and its first task (graph, hashes, cache lookups), which is silent otherwise
    if std::env::var_os("WF_NX_TRACE").is_some_and(|v| !v.is_empty()) {
        cmd.env("NX_VERBOSE_LOGGING", "true").env("NX_PERF_LOGGING", "true");
    }
    cmd.envs(env.iter().map(|(k, v)| (*k, v.as_str())));
    if let Some(path) = wf_bucket::pins::pinned_path(root) {
        cmd.env("PATH", path);
    }
    cmd
}

/// Git's own environment inside a hook: a task that runs git in a throwaway repository must not see the commit's index.
const GIT_ENV: [&str; 7] = ["GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_COMMON_DIR", "GIT_PREFIX"];

/// What one gate call did: Nx's exit code, the tasks it ran or replayed, and how many it replayed.
pub struct Gated {
    pub code: i32,
    pub tasks: usize,
    pub replayed: usize,
}

/// `nx run-many -t <targets> -p <projects>` for the pre-commit gate, stopping at the first failed task. Its output is shown
/// only when it fails. `env` is the shim's: with none the run replays and writes the local cache alone.
pub fn run_gate(nx: &Path, root: &Path, targets: &str, projects: &[String], parallel: usize, env: &[(&str, String)]) -> Gated {
    let mut cmd = command(nx, root, targets, projects, parallel, env);
    cmd.arg("--nxBail").env("NO_COLOR", "1").env_remove("FORCE_COLOR");
    for key in GIT_ENV {
        cmd.env_remove(key);
    }
    let since = std::time::SystemTime::now();
    let Ok(out) = cmd.output() else { return Gated { code: 1, tasks: 0, replayed: 0 } };
    crate::infrastructure::nx_ledger::why(since);
    let code = out.status.code().unwrap_or(1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    if code != 0 {
        use std::io::Write;
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(stdout.as_bytes());
        let _ = err.write_all(&out.stderr);
    }
    let (replayed, tasks) = replay_counts(&stdout);
    Gated { code, tasks, replayed }
}

/// `(replayed, tasks)` of one Nx run. Its closing line says `Nx read the output from the cache instead of running the command for
/// 1 out of 2 tasks.` and is left out when nothing was replayed; then the tasks are the `nx run <task>` headers it printed.
fn replay_counts(summary: &str) -> (usize, usize) {
    let said = summary.lines().find_map(|l| l.split_once("instead of running the command for ").map(|(_, counts)| counts));
    if let Some([replayed, _, _, tasks]) = said.map(|c| c.split_whitespace().take(4).collect::<Vec<_>>()).as_deref() {
        if let (Ok(r), Ok(t)) = (replayed.parse(), tasks.parse()) {
            return (r, t);
        }
    }
    let headers: std::collections::BTreeSet<&str> = summary.lines().map(|l| l.trim_start_matches(|c: char| !c.is_alphanumeric())).filter(|l| l.starts_with("nx run ")).collect();
    (0, headers.len())
}
