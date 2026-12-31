use crate::application::exchange::Exchange;
use crate::application::ports::{Agent, State, Write};
use crate::domain::operation::Mapped;
use agent_api_agent::requests::{ApprovalAnswerParams, Decision, InputAnswer, InputAnswerParams, InputDismissParams, APPROVAL_ANSWER, INPUT_ANSWER, INPUT_DISMISS};
use serde_json::Value;
use use_case::blocking::{Handler, Message};

pub struct AnswerQuestion {
    pub id: i64,
    /// `None` dismisses the question.
    pub answers: Option<Vec<String>>,
}

impl Message for AnswerQuestion {
    type Output = Mapped;
    type Error = String;
}

pub struct AnswerQuestionHandler<'a>(Exchange<'a>);

impl<'a> AnswerQuestionHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<AnswerQuestion> for AnswerQuestionHandler<'_> {
    fn handle(&mut self, AnswerQuestion { id, answers }: AnswerQuestion) -> Result<Mapped, String> {
        let key = id.to_string();
        let target = self.0.state.request_target(id)?
            .filter(|target| target.question)
            .ok_or("Unknown Conductor question")?;
        if !target.pending && self.0.state.result(Write::InputReply, &key)?.is_none() {
            return Err("Conductor question is no longer pending".into());
        }
        if let (Some(expected), Some(answers)) = (target.question_count, answers.as_ref()) {
            if answers.len() != expected {
                return Err("Answers do not match the Conductor question".into());
            }
        }
        let (method, params) = match answers {
            Some(answers) => (INPUT_ANSWER, InputAnswerParams {
                thread: target.thread, request: target.request, answer: InputAnswer::Form(answers),
            }.to_value()),
            None => (INPUT_DISMISS, InputDismissParams {
                thread: target.thread, request: target.request,
            }.to_value()),
        };
        self.0.write(Write::InputReply, &key, method, params, Value::Null)?;
        Ok(Mapped::Reply(Value::Null))
    }
}

pub struct AnswerApproval {
    pub id: i64,
    pub decision: Decision,
    pub plan: bool,
}

impl Message for AnswerApproval {
    type Output = Mapped;
    type Error = String;
}

pub struct AnswerApprovalHandler<'a>(Exchange<'a>);

impl<'a> AnswerApprovalHandler<'a> {
    pub fn new(agent: &'a mut dyn Agent, state: &'a mut dyn State) -> Self {
        Self(Exchange { agent, state })
    }
}

impl Handler<AnswerApproval> for AnswerApprovalHandler<'_> {
    fn handle(&mut self, AnswerApproval { id, decision, plan }: AnswerApproval) -> Result<Mapped, String> {
        let key = id.to_string();
        let target = self.0.state.request_target(id)?
            .filter(|target| !target.question && plan == target.plan)
            .ok_or("Unknown Conductor approval")?;
        if !target.pending && self.0.state.result(Write::ApprovalReply, &key)?.is_none() {
            return Err("Conductor approval is no longer pending".into());
        }
        let params = ApprovalAnswerParams {
            thread: target.thread,
            approval: target.request,
            decision,
        };
        self.0.write(Write::ApprovalReply, &key, APPROVAL_ANSWER, params.to_value(), Value::Null)?;
        Ok(Mapped::Reply(Value::Null))
    }
}
