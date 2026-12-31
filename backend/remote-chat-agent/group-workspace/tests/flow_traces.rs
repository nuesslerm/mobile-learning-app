//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_exec_channel::remote::{ActionOutput, ExecutorChannel};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_workspace::{FilesGroup, WorkspaceGroup, WorktreesGroup};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

#[tokio::test]
async fn given_traced_workspace_groups_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the groups over one executor, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let channel = ScriptedChannel::new(|_, _| Ok(ActionOutput { result: json!({"path": "trees/t", "branch": "b", "head": "abc", "ok": true}), output: String::new() }));
    let executors: Arc<Registry> = Arc::default();
    executors.open_executor("e1", "w", channel as Arc<dyn ExecutorChannel>).unwrap();
    let groups: Vec<Arc<dyn Group>> = vec![Arc::new(FilesGroup::new(executors.clone())), Arc::new(WorkspaceGroup::new(executors.clone())), Arc::new(WorktreesGroup::new(executors))];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked
    for (method, params) in [
        ("file.read", json!({"workspace": "w", "path": "a"})),
        ("workspace.list", json!({})),
        ("repo.list", json!({})),
        ("workspace.create", json!({"workspace": "d", "path": "sub"})),
        ("workspace.remove", json!({"workspace": "d"})),
        ("workspace.remove", json!({"workspace": "gone"})),
        ("worktree.create", json!({"workspace": "w", "worktree": "t", "branch": "b", "setup": ["true"]})),
        ("worktree.list", json!({"workspace": "w"})),
        ("worktree.setup.subscribe", json!({"workspace": "t"})),
        ("worktree.setup.cancel", json!({"workspace": "t"})),
        ("worktree.remove", json!({"workspace": "t"})),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AskFiles", vec!["ok"]),
        ("CancelSetup", vec!["ok"]),
        ("CreateWorkspace", vec!["ok"]),
        ("CreateWorktree", vec!["ok"]),
        ("FollowSetup", vec!["ok"]),
        ("ListRepos", vec!["ok"]),
        ("ListWorkspaces", vec!["ok"]),
        ("ListWorktrees", vec!["ok"]),
        ("RemoveWorkspace", vec!["ok", "error"]),
        ("RemoveWorktree", vec!["ok"]),
    ]);
}
