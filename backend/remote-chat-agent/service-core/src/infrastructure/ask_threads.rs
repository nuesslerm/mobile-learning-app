//! `ThreadTurns` on the agent group's own methods: a new thread at the ask executor's workspace, one `turn.start`, and the thread's log
//! read for what the turn said and how it ended (as `ThreadsTrigger` does for a schedule).
use rca_service_log as log;
use crate::application::ports::thread_turns::{ThreadFailure, ThreadReply, ThreadTurns, Usage};
use agent_api_agent::{events::FinishReason, lifecycle::THREAD_DELETE, ThreadView, THREAD_CREATE, TURN_START};
use agent_api_proto::{Method, Response};
use async_trait::async_trait;
use rca_agent_core::{Build, Call, Connection, Group};
use rca_group_agent::{AgentLifecycleGroup, AgentThreadsGroup, ThreadEngine};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const PAGE: usize = 200;

pub struct ThreadAsk {
    threads: Arc<AgentThreadsGroup>,
    /// Ends the thread and its CLI session once the turn has been read.
    lifecycle: Arc<AgentLifecycleGroup>,
    engine: Arc<dyn ThreadEngine>,
    workspace: String,
    deadline: Duration,
}

impl ThreadAsk {
    pub fn new(threads: Arc<AgentThreadsGroup>, lifecycle: Arc<AgentLifecycleGroup>, engine: Arc<dyn ThreadEngine>, workspace: String, deadline: Duration) -> Self {
        Self { threads, lifecycle, engine, workspace, deadline }
    }

    async fn call(&self, method: Method, params: Value) -> Result<Value, String> {
        let call = Call { id: json!("ask"), method, params: &params, build: Build { version: "", commit: "" }, listed: &[], connection: &Connection::answers_only() };
        let group: &dyn Group = if method == THREAD_DELETE { self.lifecycle.as_ref() } else { self.threads.as_ref() };
        match call.answered_by(group).await {
            Response::Result { result, .. } => Ok(result),
            Response::Error { error, .. } => Err(error.message),
        }
    }
}

#[async_trait]
impl ThreadTurns for ThreadAsk {
    async fn turn(&self, driver: &str, model: Option<&str>, prompt: &str) -> Result<ThreadReply, ThreadFailure> {
        let fail = |message: String| ThreadFailure { timeout: false, message };
        let made = self.call(THREAD_CREATE, json!({ "title": "ask", "workspace": self.workspace, "driver": driver })).await.map_err(fail)?;
        let thread = ThreadView::from_result(&made).map_err(|e| fail(e.0))?.id;
        let mut params = json!({ "thread": thread, "workspace": self.workspace, "driver": driver, "prompt": prompt, "runtime_mode": "full-access" });
        if let Some(model) = model {
            params["model"] = json!(model);
        }
        let started = self.call(TURN_START, params).await.map_err(fail)?;
        let turn = started["turn"].as_str().ok_or_else(|| fail("turn.start answered no turn".into()))?.to_string();
        let read = tokio::time::timeout(self.deadline, read_turn(self.engine.as_ref(), &thread, &turn)).await;
        // a thread nobody will return to is deleted, which also ends the CLI session it started
        if let Err(why) = self.call(THREAD_DELETE, json!({ "thread": thread })).await {
            log::warn!("ask.thread_delete_failed", thread = thread, err = why);
        }
        match read {
            Err(_) => Err(ThreadFailure { timeout: true, message: format!("the turn did not finish within {}ms", self.deadline.as_millis()) }),
            Ok(Err(message)) => Err(fail(message)),
            Ok(Ok((text, usage))) => Ok(ThreadReply { text, thread, usage }),
        }
    }
}

/// The answer of the assistant, the tokens and how the turn ended, read from the thread's log until it finishes. The answer is what it
/// said after its last tool call that it said anything after, as `claude -p` and `codex exec` print it: what comes before is narration.
async fn read_turn(engine: &dyn ThreadEngine, thread: &str, turn: &str) -> Result<(String, Option<Usage>), String> {
    let (mut after, mut text, mut usage, mut why) = (0, String::new(), None, None);
    let mut used_tool = false;
    let ended = waits::poll_until_async("the ask turn finishes", Duration::MAX, || loop {
        let page = match engine.history(thread, after, PAGE, false) {
            Ok(Some(page)) => page,
            Ok(None) => return Some(Err(format!("thread {thread} no longer exists"))),
            Err(e) => return Some(Err(e.0)),
        };
        for event in page.events.iter().inspect(|e| after = e.seq).filter(|e| e.turn.as_deref() == Some(turn)) {
            match event.kind.as_str() {
                "message.delta" if event.data.get("role").and_then(Value::as_str) == Some("assistant") => {
                    let said = event.data.get("text").and_then(Value::as_str).unwrap_or_default();
                    if used_tool && !said.trim().is_empty() {
                        text.clear();
                        used_tool = false;
                    }
                    text.push_str(said);
                }
                "tool.started" => used_tool = true,
                "usage" => usage = Some(Usage { input: event.data["input_tokens"].as_f64(), output: event.data["output_tokens"].as_f64(), reasoning: None, cache_read: event.data["cache_read_tokens"].as_f64(), cache_write: None }),
                "error" => why = event.data.get("message").and_then(Value::as_str).map(str::to_string).or(why.take()),
                "turn.finished" => {
                    return Some(match event.data.get("reason").and_then(Value::as_str).and_then(|r| serde_json::from_value::<FinishReason>(json!(r)).ok()) {
                        Some(FinishReason::Completed) => Ok(()),
                        Some(FinishReason::Interrupted) => Err("the turn was interrupted".into()),
                        _ => Err(why.take().unwrap_or_else(|| "the turn failed".into())),
                    });
                }
                _ => {}
            }
        }
        if !page.more {
            return None;
        }
    })
    .await;
    ended.unwrap_or_else(|missed| Err(missed.to_string()))?;
    Ok((text, usage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_api_agent::events::{FinishReason, Role, ThreadEvent, Usage as Tokens};
    use rca_group_agent::testing::MemoryThreads;

    fn thread(engine: &MemoryThreads) -> String {
        engine.create(rca_group_agent::NewThread { id: "t".into(), title: "ask".into(), workspace: Some("w".into()), driver: Some("claudeAgent".into()), model: None }).unwrap().id
    }

    #[tokio::test]
    async fn given_a_finished_turn_when_its_log_is_read_then_the_assistant_text_and_the_tokens_are_the_answer_and_the_user_message_is_not() {
        // Given a turn that says two things, reports its tokens and completes
        let engine = MemoryThreads::default();
        let id = thread(&engine);
        for event in [
            ThreadEvent::MessageDelta { role: Role::User, text: "question".into(), attachments: vec![] },
            ThreadEvent::MessageDelta { role: Role::Assistant, text: "the ".into(), attachments: vec![] },
            ThreadEvent::MessageDelta { role: Role::Assistant, text: "answer".into(), attachments: vec![] },
            ThreadEvent::Usage(Tokens { input_tokens: 7, output_tokens: 2, cache_read_tokens: Some(5) }),
            ThreadEvent::TurnFinished { reason: FinishReason::Completed, cause: None, provider_completion: None },
        ] {
            engine.record(&id, Some("u1"), event).unwrap();
        }
        // When the log is read
        let (text, usage) = read_turn(&engine, &id, "u1").await.unwrap();
        // Then
        assert_eq!(text, "the answer");
        assert_eq!(usage, Some(Usage { input: Some(7.0), output: Some(2.0), reasoning: None, cache_read: Some(5.0), cache_write: None }));
    }

    #[tokio::test]
    async fn given_a_turn_that_talks_between_its_tool_calls_when_its_log_is_read_then_the_answer_is_what_it_said_last() {
        // Given a turn that says what it will do, uses a tool, answers in two pieces and ends on a tool call
        let engine = MemoryThreads::default();
        let id = thread(&engine);
        let say = |text: &str| ThreadEvent::MessageDelta { role: Role::Assistant, text: text.into(), attachments: vec![] };
        let tool = |call: &str| ThreadEvent::ToolStarted { call: call.into(), tool: "bash".into(), args: json!({}) };
        for event in [say("I'll read the log first."), tool("c1"), say("\n"), say("- Start: 22:11\n"), say("- End: 22:29"), tool("c2"), ThreadEvent::TurnFinished { reason: FinishReason::Completed, cause: None, provider_completion: None }] {
            engine.record(&id, Some("u1"), event).unwrap();
        }
        // When the log is read
        let (text, _) = read_turn(&engine, &id, "u1").await.unwrap();
        // Then
        assert_eq!(text, "- Start: 22:11\n- End: 22:29");
    }

    #[tokio::test]
    async fn given_a_turn_that_failed_when_its_log_is_read_then_the_error_the_cli_reported_is_the_failure() {
        let engine = MemoryThreads::default();
        let id = thread(&engine);
        engine.record(&id, Some("u1"), ThreadEvent::Error { code: "provider".into(), message: "overloaded".into() }).unwrap();
        engine.record(&id, Some("u1"), ThreadEvent::TurnFinished { reason: FinishReason::Failed, cause: None, provider_completion: None }).unwrap();
        assert_eq!(read_turn(&engine, &id, "u1").await.unwrap_err(), "overloaded");
    }
}
