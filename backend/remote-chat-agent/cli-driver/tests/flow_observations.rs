//! Replay native protocol fixtures through live session handlers and the OTLP exporter.
use rca_cli_driver::{
    domain::{ExecEvent, TurnRequest},
    infrastructure::sessions::Sessions,
    testing::{app_server, claude_session, opencode_server},
};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use telemetry::SpanSink;

#[derive(Default, Clone)]
struct Collector(Arc<Mutex<Vec<Value>>>);
impl SpanSink for Collector {
    fn send(&self, _path: &str, body: &Value) -> Result<(), String> {
        self.0.lock().unwrap().push(body.clone());
        Ok(())
    }
}

fn key<'a>(item: &'a Value, name: &str) -> Option<&'a str> {
    item["attributes"].as_array()?.iter().find(|f| f["key"] == name)?["value"]
        .as_object()?
        .values()
        .next()?
        .as_str()
}

async fn replay(driver: &str, prompt: &str) {
    let linker = match driver {
        "codex" => app_server(),
        "claudeAgent" => claude_session(),
        _ => opencode_server(),
    };
    let sessions = Sessions::default();
    let request = TurnRequest {
        thread_id: "t".into(),
        run_id: "r".into(),
        instance_id: driver.into(),
        model: None,
        cwd: ".".into(),
        prompt: prompt.into(),
        runtime_mode: "full-access".into(),
        interaction_mode: "default".into(),
        provider_events: false,
        goal_objective: None,
        resume_goal: false,
        goal_control: None,
        reasoning_effort: None,
        fast_mode: None,
        resume: None,
        tools: None,
    };
    let mut rx = sessions.turn("w", linker, request).await.unwrap();
    let mut answer = String::new();
    if prompt == "pending" {
        assert!(sessions.interrupt("t"));
    }
    while let Some(event) = rx.recv().await {
        match event {
            ExecEvent::Text(s) => answer.push_str(&s),
            ExecEvent::Done | ExecEvent::Error(_) => break,
            _ => {}
        }
    }
    assert_eq!(answer, if prompt == "measured" { "Hi" } else { "" });
}

#[tokio::test]
async fn given_three_protocols_when_turns_end_then_the_sink_joins_usage_errors_and_cancellations() {
    // Given one local collector, without provider credentials or real processes
    let collector = Collector::default();
    let (dispatch, telemetry) = telemetry::build_with(telemetry::source!("fixture"), vec![], Some(Box::new(collector.clone())));
    let _guard = tracing::dispatcher::set_default(&dispatch);
    // When each adapter delivers text, then three calls stop without text
    for (driver, prompt) in [
        ("claudeAgent", "measured"),
        ("codex", "measured"),
        ("opencode", "measured"),
        ("opencode", "fail"),
        ("codex", "empty"),
        ("opencode", "pending"),
    ] {
        tokio::time::timeout(std::time::Duration::from_secs(5), replay(driver, prompt))
            .await
            .unwrap();
    }
    telemetry.shutdown();
    // Then every exported model span has one matching log and no fabricated usage or text
    let data = collector.0.lock().unwrap();
    let exported = serde_json::to_string(&*data).unwrap();
    for private in [
        r#""measured""#,
        r#""Hi""#,
        "data:image/",
        "Bearer ",
        "turn/start",
    ] {
        assert!(!exported.contains(private));
    }
    let mut spans = Vec::new();
    let mut logs = Vec::new();
    for batch in data.iter() {
        let span = &batch["resourceSpans"][0]["scopeSpans"][0]["spans"];
        if let Some(items) = span.as_array() {
            spans.extend(items);
        }
        let log = &batch["resourceLogs"][0]["scopeLogs"][0]["logRecords"];
        if let Some(items) = log.as_array() {
            logs.extend(items);
        }
    }
    let models: Vec<_> = spans.iter().copied().filter(|s: &&Value| s["name"] == "llm.chat").collect();
    assert_eq!(models.len(), 6);
    let mut outcomes = Vec::new();
    for s in models {
        let provider = key(s, "gen_ai.provider.name").unwrap();
        let outcome = key(s, "app.outcome").unwrap();
        let id = key(s, "app.invocation.id").unwrap();
        assert!(spans
            .iter()
            .any(|parent| parent["spanId"] == s["parentSpanId"] && parent["traceId"] == s["traceId"]));
        assert_eq!(
            logs.iter()
                .filter(|log| key(log, "invocation") == Some(id) && log["spanId"] == s["spanId"] && log["traceId"] == s["traceId"])
                .count(),
            1
        );
        let counts = (key(s, "app.usage.input"), key(s, "app.usage.output"));
        assert_eq!(key(s, "app.model.first_text_ms").is_some(), outcome == "finished");
        assert_eq!(
            counts,
            match (provider, outcome) {
                ("claude", "finished") => (Some("19"), Some("5")),
                ("codex", "finished") => (Some("23"), Some("4")),
                ("opencode", "finished") => (Some("12"), Some("2")),
                _ => (None, None),
            }
        );
        outcomes.push((provider, outcome));
    }
    outcomes.sort_unstable();
    assert_eq!(
        outcomes,
        [
            ("claude", "finished"),
            ("codex", "finished"),
            ("codex", "incomplete"),
            ("opencode", "cancelled"),
            ("opencode", "error"),
            ("opencode", "finished")
        ]
    );
}
