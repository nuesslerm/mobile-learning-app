//! What the engine and the orchestrator leave in the trace. A binary of its own, as `use_case::testing` asks.
use async_trait::async_trait;
use remote_chat_agent_core::application::ports::{Backend, EventStream, SendTurn};
use remote_chat_agent_core::application::turns::Options;
use remote_chat_agent_core::domain::queries::Shelf;
use remote_chat_agent_core::domain::types::{Body, Command, ModelSelection};
use remote_chat_agent_core::infrastructure::engine::Engine;
use remote_chat_agent_core::infrastructure::memory_store::MemoryStore;
use remote_chat_agent_core::infrastructure::orchestrator::Orchestrator;
use remote_chat_agent_core::testing::{CountingIds, FixedClock};
use serde_json::{Map, Value};
use std::sync::Arc;
use use_case::testing::Traced;

/// An agent that takes a turn, reports nothing of it, and refuses to stop its session.
struct Quiet;

#[async_trait]
impl Backend for Quiet {
    fn provider(&self) -> &str {
        "opencode"
    }
    async fn start_session(&self, _thread: &str, _runtime_mode: &str) -> Result<String, String> {
        Ok("ses_1".into())
    }
    async fn send_turn(&self, _input: &SendTurn<'_>) -> Result<(), String> {
        Ok(())
    }
    async fn interrupt_turn(&self, _thread: &str) -> Result<(), String> {
        Ok(())
    }
    async fn respond_to_request(&self, _thread: &str, _request: &str, _decision: &str) -> Result<(), String> {
        Ok(())
    }
    async fn respond_to_user_input(&self, _thread: &str, _request: &str, _answers: &Map<String, Value>) -> Result<(), String> {
        Ok(())
    }
    async fn stop_session(&self, _thread: &str) -> Result<(), String> {
        Err("still busy".into())
    }
    fn session_for(&self, _thread: &str) -> Option<String> {
        Some("ses_1".into())
    }
    fn adopt_session(&self, _thread: &str, _session: &str) {}
    async fn open_events(&self, _directory: &str) -> Result<EventStream, String> {
        Ok(Box::pin(futures_util::stream::pending()))
    }
}

fn command(id: &str, body: Body) -> Command {
    Command { command_id: id.into(), thread_id: "t".into(), body }
}

#[tokio::test]
async fn given_a_traced_engine_when_a_thread_runs_a_turn_and_is_read_then_each_use_case_is_a_span_with_its_outcome_and_a_recorded_event_is_none() {
    // Given an engine and an orchestrator over an agent that refuses to stop, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let engine = Arc::new(Engine::new(Box::new(MemoryStore::default()), "/work".into(), Arc::new(FixedClock(1_700_000_000_000)), Arc::new(CountingIds::default())));
    let orchestrator = Orchestrator::new(engine.clone(), vec![Arc::new(Quiet)], Options { tool_data: false, turn_deadline: None });

    // When a thread is created, runs a turn that is then stopped at the agent, an event is recorded, and each read is made
    let selection = ModelSelection { cli: "opencode".into(), provider_id: None, model_id: None };
    let create = Body::Create { title: "t".into(), cwd: None, model_selection: selection, runtime_mode: "full-access".into(), interaction_mode: "default".into(), branch: None, worktree_path: None };
    engine.dispatch(command("create", create), "client").unwrap();
    let start = Body::TurnStart { message_id: "m".into(), text: "go".into(), attachments: None, model_selection: None, runtime_mode: "full-access".into(), interaction_mode: "default".into(), source_proposed_plan: None, bootstrap: None };
    orchestrator.dispatch_awaiting(command("start", start), "client").await.unwrap();
    let stopped = orchestrator.dispatch_awaiting(command("stop", Body::SessionStop { created_at: "2026-12-31T00:00:00Z".into() }), "client").await;
    let stale = engine.start().unwrap();
    engine.record(command("event", Body::NeutralEvent { turn_id: None, event: serde_json::json!({"type": "usage"}) }), "agent").unwrap();
    engine.get_thread("t").unwrap();
    engine.neutral_threads().unwrap();
    engine.neutral_events("t", 0).unwrap();
    engine.search_threads("go", 1).unwrap();
    engine.thread_family("t").unwrap();
    engine.thread_shelf(Shelf::Archived, None, 1).unwrap();
    engine.get_turn_diff("t", "turn").unwrap();
    engine.subscribe_thread_with("t", None, tokio::sync::mpsc::unbounded_channel().0).unwrap();

    // Then the agent's refusal reached whoever asked, and each use case is in the trace under its own name, with how it ended
    assert_eq!((stopped.err().as_deref(), stale.len()), (Some("still busy"), 1));
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("DispatchCommand", vec!["ok", "ok", "ok"]),
        ("FollowThread", vec!["ok"]),
        ("ListThreads", vec!["ok"]),
        ("ReadEvents", vec!["ok"]),
        ("ReadFamily", vec!["ok"]),
        ("ReadShelf", vec!["ok"]),
        ("ReadThread", vec!["ok"]),
        ("ReadTurnDiff", vec!["ok"]),
        ("RecoverThreads", vec!["ok"]),
        ("SearchThreads", vec!["ok"]),
        ("StartTurn", vec!["ok"]),
        ("StopSession", vec!["error"]),
    ]);
}
