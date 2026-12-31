use agent_api_agent::lifecycle::FamilyResult;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The threads forked from the same root.
pub struct ReadFamily {
    pub thread: String,
}

impl Message for ReadFamily {
    type Output = FamilyResult;
    type Error = Refusal;
}

pub struct ReadFamilyHandler {
    runner: Arc<TurnRunner>,
}

impl ReadFamilyHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ReadFamily> for ReadFamilyHandler {
    async fn handle(&self, ReadFamily { thread }: ReadFamily) -> Result<FamilyResult, Refusal> {
        let (root, threads) = self.runner.engine().family(&thread)?;
        Ok(FamilyResult { root, threads })
    }
}
