//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_exec_channel::remote::{ActionOutput, ExecutorChannel};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_catalog::testing::{ScriptedSpeech, SetClock};
use rca_group_catalog::CatalogGroup;
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_a_traced_catalog_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a group over one executor, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let channel = ScriptedChannel::new(|_, _| Ok(ActionOutput { result: json!({"clis": [], "skills": [], "sessions": [], "truncated": false}), output: String::new() }));
    let executors: Arc<Registry> = Arc::default();
    executors.open_executor("e1", "w", channel as Arc<dyn ExecutorChannel>).unwrap();
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(CatalogGroup::new(executors, Arc::new(SetClock::at(1)), Arc::new(ScriptedSpeech::saying("hello")), None))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked
    for (method, params) in [
        ("models.list", json!({"driver": "codex"})),
        ("agents.detect", json!({})),
        ("agents.detect", json!({"executor": "gone"})),
        ("skills.list", json!({"workspace": "w"})),
        ("commands.list", json!({"driver": "codex", "workspace": "w"})),
        ("sessions.list", json!({})),
        ("speech.status", json!({})),
        ("speech.transcribe", json!({"audio": "UklGRg=="})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("DetectAgents", vec!["ok", "error"]),
        ("ListCommands", vec!["ok"]),
        ("ListModels", vec!["ok"]),
        ("ListSessions", vec!["ok"]),
        ("ListSkills", vec!["ok"]),
        ("ShowSpeech", vec!["ok"]),
        ("Transcribe", vec!["ok"]),
    ]);
}
