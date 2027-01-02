//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_group_state::testing::MemoryStore;
use rca_group_state::{StateGroup, StateHub, StateWatchGroup, KEEP};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_a_traced_state_whose_store_is_full_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the two groups over a store that takes no write, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let hub = Arc::new(StateHub::new(Arc::new(MemoryStore::full()), KEEP, 0));
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(StateGroup::new(hub.clone())), Arc::new(StateWatchGroup::new(hub))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked
    for (method, params) in [
        ("state.get", json!({"scope": "s", "key": "k"})),
        ("state.set", json!({"scope": "s", "key": "k", "value": 1})),
        ("state.compareAndSet", json!({"scope": "s", "key": "k", "expected": 2, "value": 1})),
        ("state.subscribe", json!({"scope": "s"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("FollowScope", vec!["ok"]),
        ("ReadValue", vec!["ok"]),
        ("SwapValue", vec!["ok"]),
        ("WriteValue", vec!["error"]),
    ]);
}
