//! What the mapper leaves in the trace. A binary of its own, as `use_case::testing` asks.
use agent_api_agent::requests::Decision;
use agent_api_proto::Method;
use conductor_serve::application::ports::{Agent, Claim, RequestTarget, State, Write};
use conductor_serve::domain::{history::HistoryIdentity, operation::Operation};
use conductor_serve::infrastructure::mapper::Mapper;
use serde_json::{json, Value};
use std::collections::HashMap;
use use_case::testing::Traced;

/// Answers every call with what any of them reads.
struct Willing;

impl Agent for Willing {
    fn call(&mut self, _: Method, _: Value) -> Result<Value, String> {
        Ok(json!({"thread":"t","turn":"u","workspace":"w","last_seq":0,"events":[],"items":[],"more":false}))
    }
}

/// Every chat, workspace and turn is known, and every request is new.
struct Known;

impl State for Known {
    fn claim(&mut self, _: Write, _: &str, _: &Value) -> Result<Claim, String> {
        Ok(Claim::Acquired)
    }
    fn complete(&mut self, _: Write, _: &str, _: &Value, _: &Value) -> Result<(), String> {
        Ok(())
    }
    fn result(&self, kind: Write, _: &str) -> Result<Option<Value>, String> {
        Ok(match kind {
            Write::Chat => Some(json!({"thread":{"id":"t"}})),
            Write::Workspace => Some(json!({"workspace":"w","path":"/work"})),
            Write::Turn => Some(json!({"thread":"t","turn":"u"})),
            Write::Rollback => Some(json!({"count":1})),
            _ => None,
        })
    }
    fn request_target(&self, id: i64) -> Result<Option<RequestTarget>, String> {
        Ok(Some(RequestTarget { thread: "t".into(), request: "r".into(), question: id == 1, plan: false, question_count: None, pending: true }))
    }
    fn active_turn(&self, _: &str, _: &str) -> Result<Option<String>, String> {
        Ok(Some("u".into()))
    }
    fn history_identities(&self, _: &str) -> Result<HashMap<String, HistoryIdentity>, String> {
        Ok(HashMap::new())
    }
}

#[test]
fn given_a_traced_mapper_when_every_operation_of_the_desktop_is_run_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a mapper of one project, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let mut mapper = Mapper { agent: &mut Willing, state: &mut Known, project: "p", repository: "repo" };

    // When every operation is run, a workspace of another project among them, and one that is the desktop's own
    let workspace = |project| Operation::Workspace { id: "w", project, name: "n", branch: "b", base: None, path: "/work" };
    let chat = || "c".to_string();
    let answers = [
        workspace("p"),
        workspace("other"),
        Operation::Chat { id: "c", workspace: "w", driver: "codex", model: None },
        Operation::RenameChat { chat: "c", title: "t" },
        Operation::History { chat: "c", limit: 1, offset: 0 },
        Operation::ContextUsage { chat: chat(), rpc_id: 1 },
        Operation::Rollback { chat: chat(), session: "s".into(), count: 1, rpc_id: 1, invoke_id: 1 },
        Operation::Turn { chat: chat(), workspace: "w".into(), turn: "u".into(), user_message: "m".into(), driver: "codex".into(), prompt: "hello".into(), attachment_paths: vec![], model: None, config: None },
        Operation::Steer { rpc_id: None, chat: chat(), user_message: "m".into(), prompt: "more".into() },
        Operation::Cancel { chat: chat(), turn: Some("u".into()) },
        Operation::QuestionReply { id: 1, answers: None },
        Operation::ApprovalReply { id: 2, decision: Decision::Accept, plan: false },
        Operation::Native,
    ]
    .map(|operation| mapper.run(operation).map(drop));

    // Then each use case is in the trace under its own name, and only the refused workspace is an error
    assert_eq!(answers.iter().filter(|answer| answer.is_err()).count(), 1, "{answers:?}");
    let answered = traced.answered();
    let names: Vec<_> = answered.keys().map(String::as_str).collect();
    assert_eq!(names, ["AnswerApproval", "AnswerQuestion", "CancelTurn", "CreateChat", "CreateWorkspace", "RenameChat", "RollBackChat", "ShowContextUsage", "ShowHistory", "StartTurn", "SteerTurn"]);
    assert_eq!(answered["CreateWorkspace"], ["ok", "error"]);
}
