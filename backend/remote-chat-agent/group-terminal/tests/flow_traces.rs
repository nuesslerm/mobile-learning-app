//! What the group leaves in the trace. A binary of its own, as `use_case::testing` asks.
use exec_pty::{PTY_LIST, PTY_OPEN, PTY_WRITE};
use rca_agent_core::{AgentApi, Build, Group};
use rca_exec_channel::remote::{ActionOutput, RemoteError};
use rca_exec_channel::testing::ScriptedChannel;
use rca_exec_channel::Registry;
use rca_group_terminal::{Clock, MemorySleep, TerminalGroup};
use serde_json::json;
use std::sync::Arc;
use use_case::testing::Traced;

struct Midnight;

impl Clock for Midnight {
    fn now_ms(&self) -> u64 {
        0
    }
}

#[tokio::test]
async fn given_a_traced_terminal_when_each_method_is_asked_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the group over an executor whose shells take no input, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let shells = ScriptedChannel::new(|tool, args| match tool {
        PTY_LIST => Ok(ActionOutput { result: json!({"ptys": []}), output: String::new() }),
        PTY_OPEN => Ok(ActionOutput { result: json!({"pty": args["pty"], "pid": 1, "cwd": "/repo", "cols": 80, "rows": 24}), output: String::new() }),
        PTY_WRITE => Err(RemoteError::Action { code: "IO_ERROR".into(), message: "the shell takes no input".into() }),
        _ => Ok(ActionOutput { result: json!({}), output: String::new() }),
    });
    let executors: Arc<Registry> = Arc::default();
    executors.open_executor("e1", "w", shells).unwrap();
    let group: Arc<dyn Group> = Arc::new(TerminalGroup::new(executors, Arc::new(Midnight), Arc::new(MemorySleep::default())));
    let api = AgentApi::new(vec![group]).unwrap();

    // When each method is asked
    let shell = json!({"workspace": "w", "terminal": "t"});
    for (method, params) in [
        ("terminal.open", shell.clone()),
        ("terminal.write", json!({"workspace": "w", "terminal": "t", "data": "ls"})),
        ("terminal.resize", json!({"workspace": "w", "terminal": "t", "cols": 90, "rows": 30})),
        ("terminal.rename", json!({"workspace": "w", "terminal": "t", "title": "build"})),
        ("terminal.list", json!({"workspace": "w"})),
        ("terminal.read", shell.clone()),
        ("terminal.attach", shell.clone()),
        ("terminal.subscribe", json!({"workspace": "w"})),
        ("terminal.clear", shell.clone()),
        ("terminal.sleep", json!({"workspace": "w"})),
        ("terminal.sleeping", json!({})),
        ("terminal.wake", json!({"workspace": "w"})),
        ("terminal.close", shell),
    ] {
        api.dispatch_text(Build { version: "1", commit: "c" }, &json!({"id": 1, "method": method, "params": params}).to_string()).await;
    }

    // Then each use case is in the trace under its own name, with how it ended
    let answered = traced.answered();
    let answered: Vec<_> = answered.iter().map(|(name, outcomes)| (name.as_str(), outcomes.iter().map(|o| o.as_ref()).collect::<Vec<&str>>())).collect();
    assert_eq!(answered, [
        ("AttachTerminal", vec!["ok"]),
        ("ClearTerminal", vec!["error"]),
        ("CloseTerminal", vec!["ok"]),
        ("FollowMetadata", vec!["ok"]),
        ("ListSleeping", vec!["ok"]),
        ("ListTerminals", vec!["ok"]),
        ("OpenTerminal", vec!["ok"]),
        ("ReadTerminal", vec!["ok"]),
        ("RenameTerminal", vec!["ok"]),
        ("ResizeTerminal", vec!["ok"]),
        ("SleepWorkspace", vec!["ok"]),
        ("WakeWorkspace", vec!["ok"]),
        ("WriteTerminal", vec!["error"]),
    ]);
}
