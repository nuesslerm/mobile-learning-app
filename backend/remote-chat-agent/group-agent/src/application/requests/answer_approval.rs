use agent_api_agent::requests::{ApprovalAnswerParams, ApprovalAnswerResult, Decision};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::waiting::Reply;
use rca_cli_driver::domain::Verdict;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Closes an approval in the log and gives it to who waits: a tool call of the service's own tool server, or a request of a live session.
pub struct AnswerApproval(pub ApprovalAnswerParams);

impl Message for AnswerApproval {
    type Output = ApprovalAnswerResult;
    type Error = Refusal;
}

pub struct AnswerApprovalHandler {
    runner: Arc<TurnRunner>,
}

impl AnswerApprovalHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<AnswerApproval> for AnswerApprovalHandler {
    async fn handle(&self, AnswerApproval(p): AnswerApproval) -> Result<ApprovalAnswerResult, Refusal> {
        if p.decision == Decision::AcceptEditsForSession
            && !self.runner.sessions().can_allow_edits(&p.thread, &p.approval)
        {
            return Err(Refusal::new("INVALID_PARAMS", "Only the pending Claude edit can grant session edits"));
        }
        let events = self.runner.decide(&p.thread, Command::ApprovalAnswer { approval: p.approval.clone(), decision: p.decision })?;
        // The ask is a tool call of the service's tool server that waits, or a request of a live session that waits on the CLI
        if !self.runner.waiting().resolve(&p.thread, &p.approval, Reply::Approval(p.decision)) {
            self.runner.answer_session(&p.thread, &p.approval, verdict_of(p.decision));
        }
        if p.decision == Decision::Cancel {
            self.runner.interrupt(&p.thread, None);
        }
        Ok(ApprovalAnswerResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, approval: p.approval, decision: p.decision })
    }
}

/// What a live session is told of the person's decision.
fn verdict_of(decision: Decision) -> Verdict {
    match decision {
        Decision::Accept => Verdict::Accept,
        Decision::AcceptForSession => Verdict::AcceptForSession,
        Decision::AcceptEditsForSession => Verdict::AcceptEditsForSession,
        Decision::Decline => Verdict::Decline,
        Decision::Cancel => Verdict::Cancel,
    }
}
