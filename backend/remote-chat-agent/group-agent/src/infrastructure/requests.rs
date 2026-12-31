//! The `agent.requests` group: a turn asks through the MCP tools `approval_prompt` and `ask_user`, which the service answers itself after recording the request.
//! `approval.answer`, `input.answer` and `input.dismiss` close it in the log and give the waiting call its answer, which the CLI reads as the tool's result.
use agent_api_agent::requests::{self as api, ApprovalAnswerParams, InputAnswerParams, InputDismissParams};
use agent_api_proto::{GroupName, Response};
use async_trait::async_trait;
use crate::application::requests::answer_approval::{AnswerApproval, AnswerApprovalHandler};
use crate::application::requests::answer_input::{AnswerInput, AnswerInputHandler};
use crate::application::requests::dismiss_input::{DismissInput, DismissInputHandler};
use rca_agent_core::{Call, Group, Served};
use std::sync::Arc;
use super::answers::{respond, to_value, Answer};
use super::runner::Runner;
use use_case::UseCase;

pub const SERVED: [Served; 3] = [Served::service(api::APPROVAL_ANSWER, &[]), Served::service(api::INPUT_ANSWER, &[]), Served::service(api::INPUT_DISMISS, &[])];

pub struct AgentRequestsGroup {
    answer_approval: UseCase<AnswerApproval>,
    answer_input: UseCase<AnswerInput>,
    dismiss_input: UseCase<DismissInput>,
}

impl AgentRequestsGroup {
    pub fn new(runner: Arc<Runner>) -> AgentRequestsGroup {
        let runner = runner.turns();
        AgentRequestsGroup {
            answer_approval: UseCase::bind(AnswerApprovalHandler::new(runner.clone())),
            answer_input: UseCase::bind(AnswerInputHandler::new(runner.clone())),
            dismiss_input: UseCase::bind(DismissInputHandler::new(runner.clone())),
        }
    }

    async fn answer(&self, call: &Call<'_>) -> Answer {
        let params = call.params;
        match call.method.name() {
            "approval.answer" => to_value(&self.answer_approval.run(AnswerApproval(ApprovalAnswerParams::parse(params)?)).await?),
            "input.answer" => to_value(&self.answer_input.run(AnswerInput(InputAnswerParams::parse(params)?)).await?),
            "input.dismiss" => to_value(&self.dismiss_input.run(DismissInput(InputDismissParams::parse(params)?)).await?),
            other => unreachable!("{other} is no method of agent.requests (SERVED)"),
        }
    }
}

#[async_trait]
impl Group for AgentRequestsGroup {
    fn name(&self) -> GroupName {
        api::GROUP
    }

    fn methods(&self) -> &[Served] {
        &SERVED
    }

    async fn handle(&self, call: Call<'_>) -> Response {
        let answer = self.answer(&call).await;
        respond(call.id, answer)
    }
}
