//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_group_schedules::testing::{CountingIds, FakeClock, MemoryStore, ScriptedTrigger};
use rca_group_schedules::{ScheduleGroup, ScheduleWatchGroup, Schedules, WebhookRefusal, WebhookRequest};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_traced_schedules_when_each_method_is_asked_and_the_clock_and_a_webhook_call_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the two groups over schedules in memory, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let schedules = Schedules::new(Arc::new(MemoryStore::default()), Arc::new(FakeClock::at(1)), Arc::new(CountingIds::default()), Arc::new(ScriptedTrigger::default()), 0);
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(ScheduleGroup::new(schedules.clone())), Arc::new(ScheduleWatchGroup::new(schedules.clone()))];
    let api = AgentApi::new(groups).unwrap();

    // When the service starts, its clock ticks, a stranger calls a webhook, and each method is asked
    assert_eq!((schedules.recover(), schedules.tick().await), (Ok(0), 0));
    assert_eq!(schedules.webhook("sch-1", "guess", WebhookRequest::default()).await, Err(WebhookRefusal::Rejected));
    for (method, params) in [
        ("schedule.upsert", json!({"title": "Nightly", "prompt": "run the checks", "enabled": true, "schedule": {"type": "interval", "every_ms": 60_000}, "workspace": "w", "driver": "claudeAgent"})),
        ("schedule.setEnabled", json!({"id": "sch-1", "enabled": false})),
        ("schedule.runNow", json!({"id": "sch-1"})),
        ("schedule.rotateWebhookToken", json!({"id": "sch-1"})),
        ("schedule.runs", json!({})),
        ("schedule.list", json!({})),
        ("schedule.subscribe", json!({})),
        ("schedule.delete", json!({"id": "sch-1"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AnswerWebhook", vec!["error"]),
        ("DeleteSchedule", vec!["ok"]),
        ("FollowSchedules", vec!["ok"]),
        ("ListRuns", vec!["ok"]),
        ("ListSchedules", vec!["ok"]),
        ("RecoverRuns", vec!["ok"]),
        ("RotateWebhookToken", vec!["error"]),
        ("RunSchedule", vec!["ok"]),
        ("SaveSchedule", vec!["ok"]),
        ("StartDueRuns", vec!["ok"]),
        ("SwitchSchedule", vec!["ok"]),
    ]);
}
