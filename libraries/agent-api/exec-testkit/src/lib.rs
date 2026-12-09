//! The test kit for what runs the agent CLIs and acts in a workspace (`docs/plans/rca-parity/plan.md`, section 3). It is a dev-dependency of
//! `rca-service`, `rca-exec`, `rca-cli-driver` and the `t3-serve` integration chain, and of nothing that ships (`wf check --layout` checks it: a testkit is reachable through dev-dependencies only).
//!
//! - `fakes`: the fake programs below run without a build of their own. The test process is their host: each test crate that installs one
//!   writes `exec_testkit::fake_entry!();` at its root, a program of its own (an example) calls `exec_testkit::fake_host()` first in `main`.
//! - `ScriptedCli`: one program (`scripted-cli`) installed as `claude`, `codex` and `opencode`. It prints the lines a script gives it (a
//!   recording's stream-json, and the lines of a tool call it makes through the MCP server it was started with), logs its argv, its working
//!   directory and the environment variables the script names, and then exits with the code the script gives or stays until it is killed.
//! - `app_server`: what the scripted `codex app-server` plays: the recordings of `transcripts/codex-app-server` (Codex's JSON-RPC conversation, as another client's run of the
//!   real server wrote it) and the runs a test writes with `Run`; `ScriptedCli::app_server_log` is what the server was sent.
//! - `HostedClis`: one program (`fake-hosted`) installed as `gh` and `glab` that replays the output the real CLIs print for an argv (written from
//!   their documented JSON), logs every start with its stdin, and exits with a chosen code, floods its output or hangs, so a test never needs a
//!   real account or token.
//! - `devserver`: the program `fake-devserver`, a workspace's dev server that listens on `$PORT` and answers with the environment it was started
//!   with, so a test sees what the executor gave a preview process.
//! - `RcaExec`: the real `rca-exec` binary (the path the test gives: the kit builds nothing) serving a `TempRepo` and attached
//!   to an rca service, so a file the repository holds was written by the executor.
//! - `TempRepo`: a git repository on `main` with a first commit, and git that reads no configuration of the machine.
//! - `recordings`: the stream-json each CLI prints, with where every recording came from (the cassette set `cassettes/exec-recordings`).
//! - `RcaService`: the real `rca-service` binary (the path the test gives),
//!   on a free port with a secret and a `PATH` that finds the scripted CLIs.
//! - `OpencodeServer`: the real `opencode serve` of the `PATH` on a free loopback port, with the provider key in its environment only, for the
//!   service's `POST /runs` (what `wf rca ask` drives).
//! - `FakeModel`: the program `fake-model`, an OpenAI-compatible chat-completions server that answers the rca e2e prompts from a script;
//!   `OpencodeServer::start_scripted` points an opencode at it, so the run needs no network and no key.
//! - `Tap`: a recording WebSocket proxy between a mapper or an executor and the service, which keeps the agent API calls and executor tools
//!   that went through it; `trace` turns windows on it into the method-hit trace of a chain run and the run record `wf test publish` takes.

mod testing;

#[cfg(test)]
crate::fake_entry!();

pub use testing::cassette::{Cassette, Interaction};
pub use testing::cli::ScriptedCli;
pub use testing::executor::RcaExec;
pub use testing::fakes::{fake_host, run_fake_if_asked};
pub use testing::hosted::{HostedClis, Rule, Start};
pub use testing::model::FakeModel;
pub use testing::opencode::OpencodeServer;
pub use testing::recordings::Recording;
pub use testing::repo::{git_env, TempRepo};
pub use testing::script::{Frame, Invocation, Run, Script, Step, Turn};
pub use testing::service::RcaService;
pub use testing::tap::{Seen, Tap};
pub use testing::trace::{attribute, write_replay_record, Case, Suite};

/// A stub that never ends on its own: it ends when its parent does (the test that spawned it), so a hung stub cannot outlive its test
/// and hold the lock `cargo` runs under, and at the latest after ten minutes.
pub fn hang_until_orphaned() -> ! {
    let parent = std::os::unix::process::parent_id();
    for _ in 0..600 {
        if std::os::unix::process::parent_id() != parent {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    std::process::exit(124)
}

/// Give a traced fixture time to flush completed spans before its process is reaped.
pub fn stop_fixture(child: &mut std::process::Child, signal: &str) {
    if std::env::var_os("WF_PERFORMANCE_FIXTURE").is_some() && child.try_wait().ok().flatten().is_none() {
        let _ = std::process::Command::new("kill").args([signal, &child.id().to_string()]).status();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            if child.try_wait().ok().flatten().is_some() { return; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The pinned wire inventory and the first schema-valid request fixture for each row.
pub fn performance_catalog(dir: &std::path::Path) -> Vec<(serde_json::Value, serde_json::Value)> {
    use serde_json::Value;
    let read = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap()
    };
    let corpus = read("corpus.json");
    let mut inputs = std::collections::HashMap::new();
    for generator in corpus["generators"].as_array().unwrap() {
        for case in generator["cases"].as_array().unwrap() {
            if case["tags"].as_array().unwrap().iter().any(|tag| tag == "class:valid") {
                inputs.entry(case["row"].as_str().unwrap()).or_insert(&case["input"]);
            }
        }
    }
    read("inventory.json")["endpoints"].as_array().unwrap().iter().map(|row| {
        let input = inputs.get(row["id"].as_str().unwrap()).copied().cloned().unwrap_or(Value::Null);
        (row.clone(), input)
    }).collect()
}

pub use testing::{app_server, cassette, claude, cli, devserver, executor, fakes, hosted, model, opencode, opencode_live, recordings, repo, script, service, tap, trace};
