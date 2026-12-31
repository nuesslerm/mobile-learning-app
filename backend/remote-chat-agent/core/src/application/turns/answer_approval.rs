use std::sync::Arc;
use super::Turns;
use use_case::{Handler, Message};

/// Tells the agent whether it may do what it asked to.
pub struct AnswerApproval {
    pub thread: String,
    pub request: String,
    pub decision: String,
}

impl Message for AnswerApproval {
    type Output = ();
    type Error = String;
}

pub struct AnswerApprovalHandler {
    turns: Arc<Turns>,
}

impl AnswerApprovalHandler {
    pub fn new(turns: Arc<Turns>) -> Self {
        Self { turns }
    }
}

impl Handler<AnswerApproval> for AnswerApprovalHandler {
    async fn handle(&self, AnswerApproval { thread, request, decision }: AnswerApproval) -> Result<(), String> {
        match self.turns.backend_of(&thread)? {
            Some(backend) => backend.respond_to_request(&thread, &request, &decision).await,
            None => Ok(()),
        }
    }
}
