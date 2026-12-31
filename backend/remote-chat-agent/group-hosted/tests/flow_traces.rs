//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_exec_channel::remote::{ActionOutput, ExecutorChannel};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_hosted::testing::ScriptedCredentials;
use rca_group_hosted::{HostedAuthGroup, HostedCloneGroup, HostedPrGroup};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_traced_hosted_groups_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the groups over one executor and a scripted sign-in, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let channel = ScriptedChannel::new(|_, _| Ok(ActionOutput { result: json!({}), output: String::new() }));
    let executors: Arc<Registry> = Arc::default();
    executors.open_executor("e1", "w", channel as Arc<dyn ExecutorChannel>).unwrap();
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(HostedAuthGroup::new(executors.clone(), Arc::new(ScriptedCredentials::new(Some("octocat"), "ABCD-1234")))), Arc::new(HostedCloneGroup::new(executors.clone())), Arc::new(HostedPrGroup::new(executors))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked
    for (method, params) in [
        ("pr.view", json!({"workspace": "w"})),
        ("pr.view", json!({"workspace": "gone"})),
        ("sourceControl.discover", json!({"workspace": "w"})),
        ("sourceControl.appAccess", json!({"workspace": "w", "provider": "github"})),
        ("sourceControl.signInStart", json!({"workspace": "w", "provider": "github"})),
        ("sourceControl.signInWait", json!({"workspace": "w", "provider": "github", "flow": "f"})),
        ("sourceControl.signInCancel", json!({"workspace": "w", "provider": "github", "flow": "f"})),
        ("clone.start", json!({"workspace": "w", "repo": "o/r", "dest": "r"})),
        ("clone.status", json!({"workspace": "w", "clone": "c1"})),
        ("clone.cancel", json!({"workspace": "w", "clone": "gone"})),
        ("clone.subscribe", json!({"workspace": "w"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AskProvider", vec!["ok", "error"]),
        ("CancelClone", vec!["error"]),
        ("CancelSignIn", vec!["ok"]),
        ("CheckAccess", vec!["ok"]),
        ("DiscoverProviders", vec!["ok"]),
        ("FollowClones", vec!["ok"]),
        ("ShowClone", vec!["ok"]),
        ("StartClone", vec!["ok"]),
        ("StartSignIn", vec!["ok"]),
        ("WaitForSignIn", vec!["ok"]),
    ]);
}
