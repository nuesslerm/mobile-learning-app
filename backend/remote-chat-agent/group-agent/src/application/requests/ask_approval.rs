use agent_api_agent::ThreadEvent;
use agent_api_agent::requests::Decision;
use crate::application::runner::TurnRunner;
use crate::application::waiting::Reply;
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use super::tool_result::{allow, deny};
use use_case::{Handler, Message};

/// `approval_prompt`: the thread's turn asks whether `tool_name` may run with `input`, and waits for `approval.answer`. A tool the person allowed
/// for the session is allowed again without asking.
pub struct AskApproval {
    pub thread: String,
    pub args: Value,
}

impl Message for AskApproval {
    /// The result of the tool call, a refusal included.
    type Output = Value;
    type Error = Infallible;
}

pub struct AskApprovalHandler {
    runner: Arc<TurnRunner>,
}

impl AskApprovalHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }

    async fn ask(&self, thread: &str, args: &Value) -> Value {
        let tool = args["tool_name"].as_str().unwrap_or_default().to_string();
        let input = args["input"].clone();
        if self.runner.waiting().is_granted(thread, &tool) {
            return allow(&input);
        }
        let approval = format!("approval-{}", self.runner.engine().new_id());
        let answer = self.runner.waiting().wait(thread, &approval);
        let asked = ThreadEvent::ApprovalRequested { approval: approval.clone(), tool: tool.clone(), args: input.clone() };
        if let Err(e) = self.runner.engine().record(thread, self.runner.asking_turn(thread).as_deref(), asked) {
            self.runner.waiting().forget(&approval);
            return deny(&format!("The service could not ask the person: {}", e.0), false);
        }
        match answer.await {
            Ok(Reply::Approval(Decision::Accept)) => allow(&input),
            Ok(Reply::Approval(Decision::AcceptForSession)) => {
                self.runner.waiting().grant(thread, &tool);
                allow(&input)
            }
            Ok(Reply::Approval(Decision::Decline)) => deny("The person declined this tool call.", false),
            Ok(Reply::Approval(Decision::Cancel)) => deny("The person declined this tool call and ended the turn.", true),
            _ => deny("The turn ended before the person answered.", false),
        }
    }
}

impl Handler<AskApproval> for AskApprovalHandler {
    async fn handle(&self, AskApproval { thread, args }: AskApproval) -> Result<Value, Infallible> {
        Ok(self.ask(&thread, &args).await)
    }
}
