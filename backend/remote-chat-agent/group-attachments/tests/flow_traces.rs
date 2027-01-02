//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_exec_channel::remote::{ActionOutput, ExecutorChannel};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_attachments::testing::{CountingIds, FixedClock, MemoryBlobs};
use rca_group_attachments::{Attachments, AttachmentsGroup};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_a_traced_attachments_group_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a group over one executor and a store in memory, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let channel = ScriptedChannel::new(|_, _| Ok(ActionOutput { result: json!({}), output: String::new() }));
    let executors: Arc<Registry> = Arc::default();
    executors.open_executor("e1", "w", channel as Arc<dyn ExecutorChannel>).unwrap();
    let attachments = Attachments::new(Arc::new(MemoryBlobs::default()), Arc::new(FixedClock(1)), Arc::new(CountingIds::default()), executors);
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(AttachmentsGroup::new(attachments))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked
    for (method, params) in [
        ("upload.put", json!({"id": "a1", "name": "a.txt", "mime_type": "text/plain", "kind": "file", "data": "aGk="})),
        ("attachment.get", json!({"id": "a1"})),
        ("attachment.get", json!({"id": "gone"})),
        ("attachment.stage", json!({"workspace": "w", "ids": ["a1"]})),
        ("attachment.delete", json!({"id": "a1"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("DeleteAttachment", vec!["ok"]),
        ("PutAttachment", vec!["ok"]),
        ("ReadAttachment", vec!["ok", "error"]),
        ("StageAttachments", vec!["ok"]),
    ]);
}
