//! The service's own model calls reach `opencode serve` through an executor's bridge: the configured executor's workspace carries each request as a line and
//! its answer and the server's events come back as lines. The server is the scripted one of `rca-cli-driver`.
use rca_cli_driver::testing::opencode_server;
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_agent::host::FixedLinker;
use remote_chat_agent_core::application::ports::Opencode;
use rca_service::infrastructure::exec_opencode::ExecOpencode;
use futures_util::StreamExt;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);

fn bridge(workspace: Option<&str>, connected: bool) -> ExecOpencode {
    let registry = Arc::new(Registry::default());
    if connected {
        let channel = ScriptedChannel::new(|_, _| Ok(rca_exec_channel::remote::ActionOutput { result: json!({}), output: String::new() }));
        registry.open("ask-w", channel).expect("the executor registers its workspace");
    }
    let bridge = ExecOpencode::launched_by(workspace.map(str::to_string), Arc::new(FixedLinker(opencode_server())));
    bridge.bind(registry);
    bridge
}

#[tokio::test]
async fn given_a_connected_executor_when_a_session_is_created_then_the_server_answers_through_the_bridge() {
    let bridge = bridge(Some("ask-w"), true);

    let reply = bridge.request("POST", "/session", Some(&json!({})), WAIT).await.expect("the request reaches the server");

    assert!(reply.ok(), "status {}", reply.status);
    assert_eq!(reply.json().unwrap()["id"], json!("ses-1"));
}

#[tokio::test]
async fn given_an_open_event_stream_when_a_prompt_is_sent_then_the_session_events_arrive_and_end_idle() {
    let bridge = bridge(Some("ask-w"), true);
    let mut events = bridge.open_stream("/event").await.expect("the stream opens");
    let session = bridge.request("POST", "/session", Some(&json!({})), WAIT).await.unwrap().json().unwrap()["id"].as_str().unwrap().to_string();

    let prompt = json!({"parts": [{"type": "text", "text": "hello"}]});
    bridge.request("POST", &format!("/session/{session}/prompt_async"), Some(&prompt), WAIT).await.expect("the prompt is taken");

    let mut kinds = Vec::new();
    while let Ok(Some(Ok(data))) = tokio::time::timeout(WAIT, events.next()).await {
        let kind = serde_json::from_str::<serde_json::Value>(&data).unwrap()["type"].as_str().unwrap().to_string();
        let idle = kind == "session.idle";
        kinds.push(kind);
        if idle {
            break;
        }
    }
    assert!(kinds.contains(&"session.idle".to_string()), "{kinds:?}");
}

#[tokio::test]
async fn given_no_executor_is_configured_when_a_request_is_made_then_it_fails_naming_the_setting() {
    let bridge = bridge(None, true);

    let failure = bridge.request("POST", "/session", None, WAIT).await.err().expect("an ask has nowhere to run");

    assert!(failure.contains("RCA_ASK_EXECUTOR"), "{failure}");
}

#[tokio::test]
async fn given_the_configured_executor_is_not_connected_when_a_request_is_made_then_it_fails_saying_so() {
    let bridge = bridge(Some("ask-w"), false);

    let failure = bridge.request("POST", "/session", None, WAIT).await.err().expect("the executor is not there");

    assert!(failure.contains("not connected"), "{failure}");
}
