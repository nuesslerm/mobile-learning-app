use agent_api_agent::ThreadEvent;
use crate::application::runner::TurnRunner;
use crate::application::waiting::Reply;
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use super::tool_result::content;
use use_case::{Handler, Message};

/// `ask_user`: the thread's turn asks the person a question and waits for `input.answer` (its text is the tool's result) or `input.dismiss`.
pub struct AskUser {
    pub thread: String,
    pub args: Value,
}

impl Message for AskUser {
    /// The result of the tool call, a refusal included.
    type Output = Value;
    type Error = Infallible;
}

pub struct AskUserHandler {
    runner: Arc<TurnRunner>,
}

impl AskUserHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }

    async fn ask(&self, thread: &str, args: &Value) -> Value {
        let prompt = args["question"].as_str().unwrap_or_default().to_string();
        let options: Vec<String> = args["options"].as_array().map(|all| all.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        let request = format!("input-{}", self.runner.engine().new_id());
        let answer = self.runner.waiting().wait(thread, &request);
        if let Err(e) = self.runner.engine().record(thread, self.runner.asking_turn(thread).as_deref(), ThreadEvent::InputRequested { request: request.clone(), prompt, options, questions: Vec::new() }) {
            self.runner.waiting().forget(&request);
            return content(format!("The service could not ask the person: {}", e.0), true);
        }
        match answer.await {
            Ok(Reply::Input(text)) => content(text, false),
            Ok(Reply::Dismissed) => content("The person closed the question without answering it.".into(), false),
            _ => content("The turn ended before the person answered.".into(), true),
        }
    }
}

impl Handler<AskUser> for AskUserHandler {
    async fn handle(&self, AskUser { thread, args }: AskUser) -> Result<Value, Infallible> {
        Ok(self.ask(&thread, &args).await)
    }
}
