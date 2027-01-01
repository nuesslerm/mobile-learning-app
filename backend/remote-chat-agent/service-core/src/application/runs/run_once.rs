use crate::application::ports::runs::{HostSetup, Refused, Request};
use crate::domain::run_rows::{Finished, Started};
use crate::domain::settings::Settings;
use rca_core::run_log::{parse_run_log, RunLogEntry};
use rca_core::stats::shape_stats;
use rca_ladder::ladder::{model_ladders, resolve_ladder, LadderFile};
use rca_ladder::pool_ledger::cold_pools;
use rca_ladder::run::{run_once, RunInput};
use remote_chat_agent_core::application::ports::WorkspaceFiles;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use super::answer::result_json;
use super::record::Record;
use super::staging::{sweep, Staged};
use super::{default_run_log, off_thread, read_text, Runs};
use tokio::runtime::Handle;
use use_case::{Handler, Message};

const DEFAULT_SHAPE: &str = "implementer:unit";

/// Puts one prompt to the models of a ladder until one answers, and gives the result as `RunResult` is serialised.
pub struct RunOnce(pub Request);

impl Message for RunOnce {
    type Output = Value;
    type Error = Refused;
}

pub struct RunOnceHandler {
    runs: Arc<Runs>,
}

impl RunOnceHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<RunOnce> for RunOnceHandler {
    /// The run is a blocking walk through `rca-core`'s `run_once`; it gets a thread of its own and drives the async calls it makes.
    async fn handle(&self, RunOnce(request): RunOnce) -> Result<Value, Refused> {
        let (runs, runtime) = (Arc::clone(&self.runs), Handle::current());
        off_thread(move || run(&runs, &runtime, &request)).await.unwrap_or_else(|why| Err(Refused::Stopped(why)))
    }
}

/// The rows of the run log, none when it cannot be read.
fn read_run_log(fs: &dyn WorkspaceFiles, path: &Path) -> Vec<RunLogEntry> {
    read_text(fs, path).map_or_else(Vec::new, |text| parse_run_log(&text))
}

/// The nearest ancestor holding `.git`, or the directory itself outside a checkout.
fn repo_root_from(fs: &dyn WorkspaceFiles, from: &str) -> PathBuf {
    let mut dir = PathBuf::from(from);
    for _ in 0..20 {
        if fs.exists(&dir.join(".git")) {
            return dir;
        }
        match dir.parent() {
            Some(parent) if parent != dir => dir = parent.to_path_buf(),
            _ => break,
        }
    }
    PathBuf::from(from)
}

fn run_log_in(fs: &dyn WorkspaceFiles, settings: &Settings, cwd: &str, default: &str) -> PathBuf {
    settings.dispatch_run_log.clone().unwrap_or_else(|| repo_root_from(fs, cwd).join(default))
}

fn ladders() -> &'static LadderFile {
    static LADDERS: std::sync::OnceLock<LadderFile> = std::sync::OnceLock::new();
    LADDERS.get_or_init(model_ladders)
}

fn run(runs: &Runs, runtime: &Handle, request: &Request) -> Result<Value, Refused> {
    let (fs, settings) = (&runs.files, runs.settings());
    sweep(fs.as_ref(), &settings);
    let (cwd, mut staged) = match (&request.cwd, &request.session) {
        (Some(cwd), _) if request.files.is_empty() => (cwd.clone(), None),
        (Some(_), _) => return Err(Refused::Invalid("files are staged for a run that names no cwd".into())),
        (None, Some(session)) => {
            let staged = Staged::resume(Arc::clone(fs), session, &request.files, &settings).map_err(Refused::Invalid)?;
            (staged.dir.to_string_lossy().into_owned(), Some(staged))
        }
        (None, None) => {
            let staged = Staged::create(Arc::clone(fs), &request.files, &settings, runs.ids.as_ref()).map_err(Refused::Invalid)?;
            (staged.dir.to_string_lossy().into_owned(), Some(staged))
        }
    };
    let ladders = ladders();
    let shape = request.shape.clone().unwrap_or_else(|| DEFAULT_SHAPE.to_string());
    let run_log_path = if request.cwd.is_some() { run_log_in(fs.as_ref(), &settings, &cwd, ".agents/tmp/opencode-dispatch-runs.jsonl") } else { default_run_log(&settings) };
    let ledger_store = runs.ledgers.open(runtime, &cwd).map_err(Refused::Ledger)?;
    let cooldowns = ledger_store.read();
    if let Some(why) = ledger_store.last_error() {
        return Err(Refused::Ledger(format!("the pool cooldowns could not be read: {why}")));
    }

    let pins = if request.models.is_empty() {
        // The ladder of the shape, ranked by how its models have fared, minus the pools that are cold.
        let stats = (!settings.ladder_ignore_stats).then(|| shape_stats(&read_run_log(fs.as_ref(), &run_log_path), &shape));
        let cold = cold_pools(&cooldowns, runs.now_ms()).into_iter().collect();
        resolve_ladder(&shape, ladders, &cold, stats.as_ref(), None)
    } else {
        request.models.clone()
    };
    let claude_session_id = settings.claude_session_id.clone();
    let input = RunInput {
        run_id: runs.ids.uuid(),
        cwd: cwd.clone(),
        writes_expected: shape.starts_with("implementer:") && request.auto,
        prompt: request.prompt.clone(),
        shape: Some(shape),
        pins,
        // one model the caller pinned is the one asked for (`opencode run -m`): it is neither skipped for a cold pool nor allowed to cool one
        // for everyone else; a list of candidates, or none, is a rotation that leaves the cold pools out
        honor_cold: request.models.len() != 1,
        caller: request.caller.clone().unwrap_or_else(|| "dispatch".into()),
        tier: None,
        claude_session_id,
        run_started_at: runs.now_ms(),
    };
    let record = Record::new(fs.as_ref(), &settings);
    let caller = request.caller.clone().unwrap_or_else(|| "dispatch".into());
    let began = Started { run_id: &input.run_id, prompt: &request.prompt, agent: request.agent.as_deref(), caller: &caller, claude_session_id: input.claude_session_id.as_deref(), started_ms: input.run_started_at };
    record.started(&began);
    let works_on_files = request.auto || request.files.len() > request.attach.len();
    let changed = staged.as_ref().filter(|_| works_on_files).map(|staged| || staged.changed_paths());
    let setup = HostSetup { runtime, client: &runs.client, commands: runs.commands.as_ref(), fs: fs.as_ref(), prompt: request.prompt.clone(), cwd: cwd.clone(), staged: changed.as_ref().map(|paths| paths as &dyn Fn() -> Vec<String>), pinned_cli: request.cli.clone(), ledger: ledger_store, run_log_path: run_log_path.clone(), session: request.session.clone(), agent: request.agent.clone(), variant: request.variant.clone(), title: request.title.clone(), auto: request.auto, attach: request.attach.clone(), command: request.command.clone() };
    let mut host = runs.hosts.open(setup);
    let outcome = run_once(&mut *host, &input, ladders);
    let mut result = result_json(&outcome, &*host);
    let answered = outcome.ok_attempt.and_then(|i| host.session(i).map(|s| (i, s)));
    let events = answered.as_ref().and_then(|(index, _)| host.events(*index)).unwrap_or_default();
    if let (Some((index, session)), Some(object)) = (&answered, result.as_object_mut()) {
        object.insert("session".into(), json!(session));
        if let Some(events) = host.events(*index) {
            object.insert("events".into(), Value::Array(events));
        }
        if let Some(usage) = host.usage(*index) {
            object.insert("usage".into(), json!({ "input": usage.input, "output": usage.output, "reasoning": usage.reasoning, "cacheRead": usage.cache_read, "cacheWrite": usage.cache_write }));
        }
    }
    drop(host);
    let row = read_run_log(fs.as_ref(), &run_log_path).into_iter().rev().find(|entry| entry.run_id == input.run_id);
    let tokens = row.as_ref().and_then(|r| r.tokens.as_ref()).map(|t| json!({ "total": t.total, "input": t.input, "output": t.output }));
    record.finished(&Finished { started: began, finished_ms: runs.now_ms(), ok: outcome.ok, model: row.as_ref().and_then(|r| r.model.clone()), tokens, cost: row.as_ref().and_then(|r| r.cost), events: &events });
    if let (Some(staged), Some(object)) = (staged.as_mut(), result.as_object_mut()) {
        object.insert("changes".into(), Value::Array(staged.changes()));
        staged.prune_generated();
        if let Some((_, session)) = &answered {
            staged.remember(session, request.caller.as_deref().unwrap_or("dispatch"));
        }
    }
    Ok(result)
}
