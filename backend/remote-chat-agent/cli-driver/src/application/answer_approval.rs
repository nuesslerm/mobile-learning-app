use super::live::LiveSessions;
use crate::domain::Verdict;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// Answers an approval the thread's turn asked for.
pub struct AnswerApproval {
    pub thread: String,
    pub approval: String,
    pub verdict: Verdict,
}

impl Message for AnswerApproval {
    /// Whether it was waiting.
    type Output = bool;
    type Error = Infallible;
}

pub struct AnswerApprovalHandler {
    live: LiveSessions,
}

impl AnswerApprovalHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<AnswerApproval> for AnswerApprovalHandler {
    fn handle(&mut self, AnswerApproval { thread, approval, verdict }: AnswerApproval) -> Result<bool, Infallible> {
        Ok(self.live.all().into_iter().any(|d| d.answer(&thread, &approval, verdict)))
    }
}
