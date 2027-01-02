//! What the service's use cases leave in the trace. A binary of its own, as `use_case::testing` asks.
use agent_api_agent::{FinishReason, ThreadEvent};
use async_trait::async_trait;
use rca_agent_core::{AgentApi, Build, Group};
use rca_group_agent::testing::MemoryThreads;
use rca_group_state::testing::MemoryStore;
use rca_ladder::ladder::LadderFile;
use rca_ladder::store::CooldownStore;
use rca_service_core::application::ports::generation::{Generation, Task};
use rca_service_core::application::ports::models::{Freshness, ModelTables, Models as LookedUp};
use rca_service_core::application::ports::opencode_client::Client;
use rca_service_core::application::ports::panes::{PaneRecord, PaneStore};
use rca_service_core::application::ports::runs::{AttemptHost, HostSetup, RunHosts};
use rca_service_core::application::ports::ActivityClock;
use rca_service_core::application::runs::Runs;
use rca_service_core::infrastructure::ask::Ask;
use rca_service_core::infrastructure::edits::{EditStats, Planner};
use rca_service_core::infrastructure::problems::{MobileChat, Models, ProblemGroup, Problems};
use rca_service_core::infrastructure::{ActivityGroup, EngineThreads, Notifications, NotificationsGroup, OneShotRuns, Panes, PanesGroup, ServiceGroup};
use rca_service_core::testing::MapEnv;
use remote_chat_agent_core::application::ports::Ledgers;
use remote_chat_agent_core::domain::types::{Body, Command};
use remote_chat_agent_core::infrastructure::{engine::Engine, memory_store};
use remote_chat_agent_core::testing::{CommandsPort, CountingIds, FakeCommands, FakeOpencode, FixedClock, MemoryFiles, OpencodePort};
use serde_json::{json, Map, Value};
use std::sync::Arc;
use tokio::sync::mpsc;
use use_case::testing::Traced;

const NOW: u64 = 1_700_000_000_000;

struct Now;

impl ActivityClock for Now {
    fn now_ms(&self) -> u64 {
        NOW
    }
}

struct NoPanes;

impl PaneStore for NoPanes {
    fn load(&self) -> Result<Vec<PaneRecord>, String> {
        Ok(vec![])
    }

    fn save(&self, _: &[PaneRecord]) -> Result<(), String> {
        Ok(())
    }
}

/// A cooldown ledger that is down, so no run starts.
struct NoLedger;

impl Ledgers for NoLedger {
    fn open(&self, _: &tokio::runtime::Handle, _: &str) -> Result<Box<dyn CooldownStore>, String> {
        Err("the ledger is down".into())
    }
}

struct NoModels;

impl ModelTables for NoModels {
    fn models(&self, _: Freshness) -> Arc<LookedUp> {
        Arc::new(LookedUp { asked_at: 0, rows: vec![], ladder_file: LadderFile { pools: Default::default(), models: Default::default(), ladders: Default::default() }, misses: vec![] })
    }
}

struct NoHosts;

impl RunHosts for NoHosts {
    fn open<'a>(&self, _: HostSetup<'a>) -> Box<dyn AttemptHost + 'a> {
        unreachable!("no run starts without its ledger")
    }
}

/// Writes a whole answer at once; a screenshot's first draft names a second reading of the task.
struct Tutor;

#[async_trait]
impl Generation for Tutor {
    async fn generate(&self, task: Task, _: &str, output: mpsc::Sender<String>) -> Result<(), String> {
        let first = task.sources.iter().any(|s| s.image.is_some()) && !task.prompt.contains("alternate request");
        let question = if first { "Return the first pair\nAlternative — Return all pairs" } else { "Return all pairs" };
        let value = ["distinct further", "meaningful standard"].iter().position(|level| task.prompt.contains(level)).map_or(0, |i| i + 1);
        output.send(format!("## Question\n{question}\n## Answer\nScan\n## Code\n~~~python\nreturn {value}\n~~~\n## Example\nOne\n## Takeaway\nOne\n## Walkthrough\nOne\n## Cost\nO(1)")).await.map_err(|e| e.to_string())
    }
}

fn runs() -> (OneShotRuns, Client) {
    let env = Arc::new(MapEnv::new("/home".into(), Some("/work".into()), "/tmp".into()));
    let client = Client::new(Arc::new(OpencodePort(FakeOpencode::new())), Arc::new(FixedClock(NOW)), env);
    let runs = Runs::new(client.clone(), Arc::new(CommandsPort(FakeCommands::new())), Arc::new(NoLedger), Arc::new(MemoryFiles::new()), Arc::new(NoHosts), Arc::new(CountingIds::default()), Arc::new(NoModels));
    (OneShotRuns::new(runs), client)
}

fn reader() -> (ProblemGroup, MobileChat) {
    let engine = Arc::new(Engine::new(Box::new(Arc::new(memory_store::MemoryStore::default())), "/work".into(), Arc::new(FixedClock(NOW)), Arc::new(CountingIds::default())));
    let models = Models { now: tokio::time::Instant::now, share_task: false, provider: Arc::new(Tutor), primary: "tutor".into(), fallback: None };
    let problems = Problems::new(Arc::new(EngineThreads::new(engine.clone())), Arc::new(MemoryStore::default()), models, "/work".into()).unwrap();
    (ProblemGroup::new(problems.clone()), MobileChat::new(problems, engine))
}

async fn call(api: &AgentApi, method: &str, params: Value) -> Value {
    api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": method, "method": method, "params": params}).to_string()).await
}

/// The answer to `method`, which the service must not refuse.
async fn ask(api: &AgentApi, method: &str, params: Value) -> Value {
    let answer = call(api, method, params).await;
    assert!(answer["error"].is_null(), "{method}: {answer}");
    answer["result"].clone()
}

/// Waits until the library has `count` answers and none is still being written, as a client that follows it sees it.
async fn settled(api: &AgentApi, chat: &MobileChat, count: usize) {
    let mut changes = chat.subscribe();
    loop {
        let library = ask(api, "problem.get", json!({})).await;
        let answers = library["answers"].as_array().unwrap();
        if answers.len() >= count && answers.iter().all(|a| a["status"] != "working") {
            return;
        }
        changes.recv().await.unwrap();
    }
}

fn screenshot(id: &str, trial: &str) -> Value {
    json!({"id": id, "trial": trial, "sources": [{"id": id, "kind": "image", "text": "Screenshot", "at": 1, "image": "data:image/png;base64,AQID"}]})
}

fn send(chat: &MobileChat, thread: &str, body: Body) {
    chat.dispatch(&Command { command_id: "c".into(), thread_id: thread.into(), body }).unwrap().unwrap();
}

#[tokio::test(start_paused = true)]
async fn given_a_traced_service_when_each_front_door_is_used_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the front doors of the service, a ledger that is down, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let (runs, client) = runs();
    let threads = Arc::new(MemoryThreads::default());
    let notifications = Notifications::new(Arc::new(Now), "epoch-1234".into());
    let panes = Panes::new(Arc::new(Now), Arc::new(NoPanes), threads.clone());
    let (problems, chat) = reader();
    let groups: Vec<Arc<dyn Group>> = vec![
        Arc::new(ServiceGroup),
        Arc::new(ActivityGroup::new(Arc::new(Now))),
        Arc::new(NotificationsGroup::new(notifications.clone())),
        Arc::new(PanesGroup::new(panes.clone())),
        Arc::new(problems),
    ];
    let api = AgentApi::new(groups).unwrap();

    // When the service's own state is read and changed
    let over = ThreadEvent::TurnFinished { reason: FinishReason::Completed, cause: None, provider_completion: None };
    notifications.hear(threads.as_ref(), "t", &over);
    panes.hear("t", &over);
    for (method, params) in [
        ("service.logs", json!({})),
        ("service.clientActivity", json!({"client": "phone", "kind": "mobile", "visible": true, "focused": true, "recently_interacted": true, "scopes": [], "observed_at_ms": 0})),
        ("notification.since", json!({"after_seq": 0})),
        ("notification.subscribe", json!({})),
        ("pane.list", json!({})),
        ("pane.mark", json!({"panes": ["thread:t"], "mark": "read"})),
    ] {
        ask(&api, method, params).await;
    }

    // And the runs are asked for, with a voice edit planned through them
    runs.sweep().await.unwrap();
    runs.models(Freshness::Known).await.unwrap();
    runs.purge("test".into()).await.unwrap();
    runs.clear_cooldown("pool".into()).await.unwrap_err();
    runs.log(None);
    runs.list(None, None);
    runs.detail("none".into());
    assert!(Planner::new(client, &Ask::new(&runs)).plan("add a line", "x = 1", "python").await.is_err());
    EditStats::new(&MemoryFiles::new()).record(Map::new());

    // And two screenshots, the first with two readings, are solved, followed up, read and thrown away
    ask(&api, "problem.subscribe", json!({})).await;
    ask(&api, "problem.create", screenshot("root", "combined")).await;
    settled(&api, &chat, 4).await;
    ask(&api, "problem.create", screenshot("second", "interpret")).await;
    settled(&api, &chat, 7).await;
    ask(&api, "problem.source", json!({"id": "root", "source": "root"})).await;
    ask(&api, "problem.destination", json!({})).await;
    ask(&api, "problem.select", json!({"id": "root"})).await;
    assert_eq!(call(&api, "problem.retry", json!({"id": "root"})).await["error"]["message"], "not retryable");
    let thread = chat.summaries()[0].id.clone();
    chat.thread(&thread).unwrap();
    send(&chat, &thread, Body::TurnStart { message_id: "m".into(), text: "Why?".into(), attachments: None, model_selection: None, runtime_mode: "full-access".into(), interaction_mode: "default".into(), source_proposed_plan: None, bootstrap: None });
    settled(&api, &chat, 7).await;
    send(&chat, &thread, Body::Archive);
    send(&chat, &thread, Body::Delete);

    // Then each use case is in the trace under its own name, with how it first ended (`DispatchCommand` and `ReadThread` are the thread engine's)
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes[0].as_str())).collect();
    assert_eq!(answered, [
        ("ArchiveProblem", "ok"),
        ("AskModel", "error"),
        ("CaptureProblem", "ok"),
        ("ClearCooldown", "error"),
        ("ContinueProblem", "ok"),
        ("DeleteProblem", "ok"),
        ("DispatchCommand", "ok"),
        ("FollowLibrary", "ok"),
        ("FollowNotifications", "ok"),
        ("GenerateAnswer", "ok"),
        ("InterpretScreenshot", "ok"),
        ("ListChats", "ok"),
        ("ListPanes", "ok"),
        ("ListRuns", "ok"),
        ("MarkPanes", "ok"),
        ("MovePane", "ok"),
        ("OptimizeAnswer", "ok"),
        ("PlanEdits", "error"),
        ("PostNotification", "ok"),
        ("PurgeSessions", "ok"),
        ("ReadChat", "ok"),
        ("ReadDestination", "ok"),
        ("ReadLibrary", "ok"),
        ("ReadModels", "ok"),
        ("ReadNotifications", "ok"),
        ("ReadRun", "ok"),
        ("ReadRunLog", "ok"),
        ("ReadServiceLogs", "ok"),
        ("ReadSource", "ok"),
        ("ReadThread", "ok"),
        ("RecordEdit", "ok"),
        ("ReportActivity", "ok"),
        ("RetryAnswer", "error"),
        ("RunOnce", "error"),
        ("SelectAnswer", "ok"),
        ("SolveAlternate", "ok"),
        ("SweepSessions", "ok"),
    ]);
}
