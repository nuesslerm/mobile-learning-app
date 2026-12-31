//! The build engine this repository uses: Nx, reached through `tooling/build-engine/graph.ts` and `tooling/build-engine/run.ts`. The only file here that names it.
use crate::domain::{Engine, Graph, Outcome, Reader, Request, Saved, Target};
use crate::infrastructure::shared_passes;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;
use build_cache::cache;

const GRAPH: &str = "tooling/build-engine/graph.ts";
const RUN: &str = "tooling/build-engine/run.ts";
const GRAPH_DEADLINE: Duration = Duration::from_secs(600);

/// Git's own environment inside a hook: a test that runs git in a throwaway repository must not see the commit's index.
const GIT_ENV: [&str; 7] = ["GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_COMMON_DIR", "GIT_PREFIX"];

struct Nx {
    root: PathBuf,
    parallel: usize,
}

/// The engine of the workspace at `root`, running up to `parallel` targets at once.
pub fn open(root: &Path, parallel: usize) -> impl Engine {
    Nx { root: root.to_path_buf(), parallel }
}

impl Nx {
    fn script(&self, file: &str) -> Command {
        let mut command = Command::new("node");
        command.args(["--disable-warning=MODULE_TYPELESS_PACKAGE_JSON", file]).current_dir(&self.root).stdin(Stdio::null());
        for key in GIT_ENV {
            command.env_remove(key);
        }
        if let Some(path) = toolchain::pins::pinned_path(&self.root) {
            command.env("PATH", path);
        }
        command
    }
}

impl Engine for Nx {
    fn targets(&self) -> Result<Graph, String> {
        let output = waits::output(self.script(GRAPH).arg("--hash"), GRAPH_DEADLINE).map_err(|why| format!("{GRAPH}: {why}"))?;
        if !output.status.success() {
            return Err(format!("{GRAPH}: {}: {}", output.status, String::from_utf8_lossy(&output.stderr).trim()));
        }
        serde_json::from_slice(&output.stdout).map_err(|why| format!("{GRAPH} printed no graph: {why}"))
    }

    fn passed(&self, targets: &[&Target]) -> Result<Saved, String> {
        shared_passes::of(targets)
    }

    fn run(&self, Request { ids, fresh, env, staged, reader }: Request<'_>) -> Result<Vec<Outcome>, String> {
        let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
        let (request, results) = (dir.path().join("request.json"), dir.path().join("results.json"));
        std::fs::write(&request, json!({"targets": ids, "parallel": self.parallel, "fresh": fresh, "results": results}).to_string()).map_err(|why| why.to_string())?;
        let shim = cache::Shim::start(&self.root, if staged { cache::Scope::Staged } else { cache::Scope::Tree })?;
        let mut command = self.script(RUN);
        // stdout is the caller's JSON, so what the targets print goes to stderr or to the reader
        command.arg(&request).envs(env).envs(cache::env_of(&shim)).stdout(if reader.is_some() { Stdio::piped() } else { Stdio::from(std::io::stderr()) });
        let status = finish(command, reader).map_err(|why| format!("{RUN}: {why}"))?;
        let cache_code = cache::finish(shim, 0);
        let rows = std::fs::read_to_string(&results).map_err(|_| format!("{RUN} ended with {status} before it ran a target"))?;
        let outcomes: Vec<Outcome> = serde_json::from_str(&rows).map_err(|why| format!("{RUN} left no results: {why}"))?;
        if cache_code != 0 {
            return Err("the targets ran, but their passes were not saved to the shared store".into());
        }
        Ok(outcomes)
    }
}

/// Runs the command to its end. A process a test left behind can hold the pipe open, so the reader gets a moment to finish, not forever.
fn finish(mut command: Command, reader: Option<Reader>) -> std::io::Result<ExitStatus> {
    const LEFTOVER: Duration = Duration::from_secs(2);
    let mut child = waits::spawn(&mut command)?;
    let Some((output, reader)) = child.stdout.take().zip(reader) else { return child.wait() };
    let (done, read) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        reader(Box::new(output));
        let _ = done.send(());
    });
    let status = child.wait()?;
    let _ = read.recv_timeout(LEFTOVER);
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked_of(script: &str) -> Result<Graph, String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("tooling/build-engine")).unwrap();
        std::fs::write(dir.path().join(GRAPH), script).unwrap();
        open(dir.path(), 1).targets()
    }

    #[test]
    fn given_an_engine_that_breaks_or_answers_in_another_shape_when_asked_for_targets_then_the_error_says_which() {
        // Given a graph script that throws, one that prints a target without its kind, and one that keeps to the shape
        // When each is asked for its targets
        let broke = asked_of("throw new Error('no lock file');").unwrap_err();
        let other = asked_of(r#"console.log('{"files": [], "targets": [{"id": "a:test", "package": "a", "dir": "a", "files": []}]}');"#).unwrap_err();
        let kept = asked_of(r#"console.log('{"files": ["a.ts"], "targets": [{"id": "a:test", "package": "a", "dir": "a", "kind": "test", "files": [0], "hash": "1"}]}');"#).unwrap();

        // Then the first says what broke, the second what is missing, and the third is read
        assert!(broke.starts_with(GRAPH) && broke.contains("no lock file"), "{broke}");
        assert!(other.contains("missing field `kind`"), "{other}");
        assert_eq!((kept.targets[0].id.as_str(), kept.targets[0].saved), ("a:test", false));
    }
}
