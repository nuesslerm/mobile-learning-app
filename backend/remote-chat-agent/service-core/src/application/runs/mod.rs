//! One-shot runs (`use-cases/runOnce.ts`): a prompt put to the models of a ladder, one after the other, until one gives an answer that
//! passes the output checks. What decides which model is next, which pools are cold, how a failure is classed and what a run leaves in
//! the run log is `rca-core`, which `wf rca ask` shares; this module is the attempt (a turn against opencode, its tool calls folded
//! into events), the files of its session, the diff of what a run wrote, and the result as JSON.

pub mod clear_cooldown;
pub mod list_runs;
pub mod purge_sessions;
pub mod read_models;
pub mod read_run;
pub mod read_run_log;
pub mod run_once;
pub mod sweep_sessions;
mod answer;
mod record;
mod staging;

use crate::domain::settings::Settings;
use remote_chat_agent_core::application::ports::{Commands, IdSource, Ledgers, WorkspaceFiles};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use super::ports::models::ModelTables;
use super::ports::opencode_client::Client;
use super::ports::runs::RunHosts;
use super::ports::Ports;

/// What every action on the runs works with.
pub struct Runs {
    client: Client,
    commands: Arc<dyn Commands>,
    ledgers: Arc<dyn Ledgers>,
    files: Arc<dyn WorkspaceFiles>,
    hosts: Arc<dyn RunHosts>,
    ids: Arc<dyn IdSource>,
    models: Arc<dyn ModelTables>,
}

impl Runs {
    #[allow(clippy::too_many_arguments)]
    pub fn new(client: Client, commands: Arc<dyn Commands>, ledgers: Arc<dyn Ledgers>, files: Arc<dyn WorkspaceFiles>, hosts: Arc<dyn RunHosts>, ids: Arc<dyn IdSource>, models: Arc<dyn ModelTables>) -> Self {
        Self { client, commands, ledgers, files, hosts, ids, models }
    }

    fn settings(&self) -> Settings {
        self.client.env().settings()
    }

    fn now_ms(&self) -> i64 {
        self.client.now_ms() as i64
    }
}

impl From<&Ports> for Runs {
    fn from(ports: &Ports) -> Self {
        Self::new(ports.client.clone(), ports.ask_commands.clone(), ports.ledgers.clone(), ports.ask_files.clone(), ports.hosts.clone(), ports.orch.engine.ids(), ports.models.clone())
    }
}

/// Runs blocking `work` on a thread of its own, inside the span of the use case that asked for it; the error says why it stopped.
async fn off_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let span = tracing::Span::current();
    tokio::task::spawn_blocking(move || span.in_scope(work)).await.map_err(|e| e.to_string())
}

fn read_text(fs: &dyn WorkspaceFiles, path: &Path) -> Option<String> {
    fs.read(path).and_then(|bytes| String::from_utf8(bytes).ok())
}

/// The run log of runs that name no checkout: `OPENCODE_DISPATCH_RUN_LOG`, else one in the ask directory.
fn default_run_log(settings: &Settings) -> PathBuf {
    settings.dispatch_run_log.clone().unwrap_or_else(|| settings.ask_root.join("runs.jsonl"))
}
