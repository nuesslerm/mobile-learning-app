//! What the gateway leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_group_gateway::testing::{CountingIds, FixedKeys, MemoryTokens, ScriptedUpstream};
use rca_group_gateway::{Gateway, Inbound, Reply};
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_a_traced_gateway_when_a_turn_calls_before_and_after_its_end_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a gateway that holds one key, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let keys = Arc::new(FixedKeys(vec![("GATEWAY_ANTHROPIC_API_KEY", "key")]));
    let gateway = Gateway::new(Arc::new(MemoryTokens::default()), keys, ScriptedUpstream::streaming(&["ok"]), Arc::new(CountingIds::default()), None);
    let call = || Inbound { method: "POST".into(), path: "/v1/messages".into(), query: None, headers: vec![], body: b"{}".to_vec() };

    // When a turn mints, calls, ends and calls again
    gateway.set_reroutes(vec![]);
    let minted = gateway.mint("t", "anthropic").unwrap();
    let during = gateway.forward("anthropic", Some(&minted.token), call()).await;
    gateway.release("t");
    let after = gateway.forward("anthropic", Some(&minted.token), call()).await;

    // Then each use case is in the trace, and only the call after the end is an error
    assert!(matches!((during, after), (Reply::Answer(_), Reply::Refused(_))));
    let answered = traced.answered();
    assert_eq!(answered.keys().map(String::as_str).collect::<Vec<_>>(), ["ForwardRequest", "MintToken", "ReleaseToken", "ReplaceReroutes"]);
    assert_eq!(answered["ForwardRequest"], ["ok", "error"]);
}
