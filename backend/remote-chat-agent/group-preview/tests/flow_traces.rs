//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_exec_channel::Registry;
use rca_group_preview::testing::{CountingIds, FakeClock};
use rca_group_preview::{PreviewGroup, PreviewSessionGroup, PreviewWatchGroup, Previews};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_traced_previews_on_a_host_with_no_executor_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the three groups with no executor attached, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let executors: Arc<Registry> = Arc::default();
    let previews = Previews::new(Arc::new(FakeClock::at(1)), Arc::new(CountingIds::default()), 0);
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(PreviewGroup::new(executors)), Arc::new(PreviewSessionGroup::new(previews.clone(), None)), Arc::new(PreviewWatchGroup::new(previews))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked: the ids count from one, so the epoch is the first and the tab the second
    for (method, params) in [
        ("preview.servers", json!({"workspace": "w"})),
        ("preview.open", json!({"thread": "t"})),
        ("preview.report", json!({"thread": "t", "tab": "tab-2", "nav": {"state": "idle"}, "can_go_back": false, "can_go_forward": false})),
        ("preview.resize", json!({"thread": "t", "tab": "tab-2", "viewport": {"mode": "fill"}})),
        ("preview.adjust", json!({"thread": "t", "tab": "no-such-tab", "zoom": 2.0})),
        ("preview.list", json!({"thread": "t"})),
        ("preview.subscribe", json!({})),
        ("preview.close", json!({"thread": "t"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AdjustTab", vec!["error"]),
        ("AskDevServer", vec!["error"]),
        ("CloseTabs", vec!["ok"]),
        ("FollowTabs", vec!["ok"]),
        ("ListTabs", vec!["ok"]),
        ("OpenTab", vec!["ok"]),
        ("ReportTab", vec!["ok"]),
        ("ResizeTab", vec!["ok"]),
    ]);
}
