//! What the four groups leave in the trace. A binary of its own, as `use_case::testing` asks.
use rca_agent_core::{AgentApi, Build, Group};
use rca_cli_driver::testing::ScriptedOpencode;
use rca_exec_channel::mcp::{ServiceTools, APPROVAL_PROMPT, ASK_USER};
use rca_exec_channel::remote::{ActionOutput, ExecutorChannel};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_agent::host::FixedLinker;
use rca_group_agent::testing::MemoryThreads;
use rca_group_agent::{AgentLifecycleGroup, AgentQueueGroup, AgentRequestsGroup, AgentThreadsGroup, McpEndpoint, Runner};
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::testing::Traced;

struct Mcp;

impl McpEndpoint for Mcp {
    fn url(&self, thread: &str) -> String {
        format!("http://127.0.0.1:1/mcp/{thread}")
    }
}

#[tokio::test]
async fn given_traced_groups_when_each_method_and_tool_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the four groups over an engine that keeps threads and refuses their lifecycle, and what they trace
    let traced = Traced::default();
    let _watching = traced.watch();
    let executors = Arc::new(Registry::default());
    executors.open("w1", ScriptedChannel::new(|_, _| Ok(ActionOutput { result: json!({}), output: String::new() })) as Arc<dyn ExecutorChannel>).unwrap();
    let runner = Runner::new(Arc::new(MemoryThreads::default()), executors, Arc::new(FixedLinker(ScriptedOpencode::new().linker())), Arc::new(Mcp));
    let groups: Vec<Arc<dyn Group>> = vec![
        Arc::new(AgentThreadsGroup::new(runner.clone(), None)),
        Arc::new(AgentRequestsGroup::new(runner.clone())),
        Arc::new(AgentQueueGroup::new(runner.clone())),
        Arc::new(AgentLifecycleGroup::new(runner.clone())),
    ];
    let api = AgentApi::new(groups).unwrap();

    // When each method is asked about one thread, and a turn's CLI calls the two tools for a thread nobody made
    let mut unparsed = Vec::new();
    for (method, more) in [
        ("thread.create", json!({"workspace": "w1", "driver": "opencode"})),
        ("thread.get", json!({})),
        ("thread.rename", json!({"title": "Notes"})),
        ("thread.subscribe", json!({})),
        ("thread.history", json!({})),
        ("thread.transcript", json!({})),
        ("turn.interrupt", json!({})),
        ("turn.start", json!({"workspace": "w9", "driver": "opencode", "prompt": "p"})),
        ("thread.launch", json!({"workspace": "w9", "driver": "opencode", "prompt": "p"})),
        ("thread.archive", json!({})),
        ("thread.delete", json!({})),
        ("thread.fork", json!({})),
        ("thread.settle", json!({"state": "settled"})),
        ("thread.family", json!({})),
        ("thread.forceStop", json!({})),
        ("item.get", json!({"seq": 1})),
        ("workflow.stop", json!({"turn": "u"})),
        ("thread.mergeBack", json!({"into": "other"})),
        ("thread.rollback", json!({"turn": "u"})),
        ("thread.detach", json!({"session": "s"})),
        ("turn.retry", json!({"turn": "u"})),
        ("queue.list", json!({})),
        ("queue.add", json!({"prompt": "p"})),
        ("queue.edit", json!({"item": "q", "prompt": "p"})),
        ("queue.editHold", json!({"item": "q", "edit": "e", "action": "acquire", "expected_prompt": "p"})),
        ("queue.move", json!({"item": "q"})),
        ("queue.delete", json!({"item": "q"})),
        ("queue.resume", json!({})),
        ("turn.steer", json!({"prompt": "p"})),
        ("approval.answer", json!({"approval": "a", "decision": "accept"})),
        ("input.answer", json!({"request": "r", "answer": "yes"})),
        ("input.dismiss", json!({"request": "r"})),
    ] {
        let mut params = json!({"thread": "t"});
        params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        unparsed.extend(unparsed_by(&api, method, params).await);
    }
    for (method, params) in [("thread.list", json!({})), ("thread.search", json!({"query": "note"})), ("thread.shelf", json!({"shelf": "archived"}))] {
        unparsed.extend(unparsed_by(&api, method, params).await);
    }
    assert_eq!(unparsed, Vec::<Value>::new());
    runner.call("nobody", APPROVAL_PROMPT, &json!({"tool_name": "write_file", "input": {}})).await;
    runner.call("nobody", ASK_USER, &json!({"question": "Which?"})).await;

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AddPrompt", vec!["error"]),
        ("AnswerApproval", vec!["error"]),
        ("AnswerInput", vec!["error"]),
        ("ArchiveThread", vec!["error"]),
        ("AskApproval", vec!["ok"]),
        ("AskUser", vec!["ok"]),
        ("CreateThread", vec!["ok"]),
        ("DeletePrompt", vec!["error"]),
        ("DeleteThread", vec!["error"]),
        ("DetachSession", vec!["error"]),
        ("DismissInput", vec!["error"]),
        ("EditPrompt", vec!["error"]),
        ("FollowThread", vec!["ok"]),
        ("ForceStopTurn", vec!["error"]),
        ("ForkThread", vec!["error"]),
        ("HoldPrompt", vec!["error"]),
        ("InterruptTurn", vec!["error"]),
        ("LaunchThread", vec!["error"]),
        ("ListQueue", vec!["error"]),
        ("ListThreads", vec!["ok"]),
        ("MergeBack", vec!["error"]),
        ("MovePrompt", vec!["error"]),
        ("ReadFamily", vec!["error"]),
        ("ReadHistory", vec!["ok"]),
        ("ReadItem", vec!["error"]),
        ("ReadShelf", vec!["error"]),
        ("ReadThread", vec!["ok"]),
        ("ReadTranscript", vec!["ok"]),
        ("RenameThread", vec!["error"]),
        ("ResumeQueue", vec!["error"]),
        ("RetryTurn", vec!["error"]),
        ("RollBackThread", vec!["error"]),
        ("SearchThreads", vec!["error"]),
        ("SettleThread", vec!["error"]),
        ("StartTurn", vec!["error"]),
        ("SteerTurn", vec!["error"]),
        ("StopWorkflow", vec!["error"]),
    ]);
}

/// Asks `method`, and gives back the answer when its parameters were refused: such a request reaches no use case.
async fn unparsed_by(api: &AgentApi, method: &str, params: Value) -> Option<Value> {
    let answer = api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": method, "method": method, "params": params}).to_string()).await;
    (answer["error"]["code"] == json!("INVALID_PARAMS")).then_some(answer)
}
