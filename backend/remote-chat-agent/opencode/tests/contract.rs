use remote_chat_agent_opencode::EventMapper;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[test]
fn given_a_failed_turn_when_idle_arrives_then_failure_precedes_idle_and_does_not_leak_into_the_next_turn() {
    let mut mapper = EventMapper::new(Arc::new(Mutex::new(HashMap::new())));
    mapper.map(&json!({"type": "session.error", "properties": {"sessionID": "session-a", "error": "provider unavailable"}}));
    let idle = json!({"type": "session.idle", "properties": {"sessionID": "session-a"}});

    let failed = mapper.map(&idle);
    assert_eq!(failed.iter().map(|event| event.kind.as_str()).collect::<Vec<_>>(), ["session.turn.completed", "session.idle"]);
    assert_eq!(failed[0].props, json!({"sessionID": "session-a", "state": "failed"}));
    assert_eq!(mapper.map(&idle)[0].props, json!({"sessionID": "session-a", "state": "completed"}));
}

#[test]
fn given_duplicate_assistant_updates_when_adapted_then_usage_is_counted_once_per_message_and_session() {
    let mut mapper = EventMapper::new(Arc::new(Mutex::new(HashMap::new())));
    let update = |session| json!({"type": "message.updated", "properties": {"info": {
        "role": "assistant", "sessionID": session, "id": "message-1", "providerID": "provider", "modelID": "model",
        "tokens": {"input": 12, "output": 8, "cache": {"read": 3, "write": 4}}
    }}});

    let first = mapper.map(&update("session-a"));
    assert_eq!(first.iter().map(|event| event.kind.as_str()).collect::<Vec<_>>(), ["session.model.used", "session.usage.updated", "message.updated"]);
    assert_eq!(first[1].props, json!({"sessionID": "session-a", "input": 12, "output": 8, "cached": 7}));
    let duplicate = mapper.map(&update("session-a"));
    assert_eq!(duplicate.len(), 1);
    assert_eq!(duplicate[0].kind, "message.updated");
    assert_eq!(mapper.map(&update("session-b"))[1].props["sessionID"], "session-b");
}
