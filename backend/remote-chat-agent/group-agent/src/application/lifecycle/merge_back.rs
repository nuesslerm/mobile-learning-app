use agent_api_agent::lifecycle::{MergeBackParams, MergeBackResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Leaves what a fork said as context for the next prompt of the thread it goes back into.
pub struct MergeBack(pub MergeBackParams);

impl Message for MergeBack {
    type Output = MergeBackResult;
    type Error = Refusal;
}

pub struct MergeBackHandler {
    runner: Arc<TurnRunner>,
}

impl MergeBackHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<MergeBack> for MergeBackHandler {
    async fn handle(&self, MergeBack(p): MergeBack) -> Result<MergeBackResult, Refusal> {
        let events = self.runner.decide(&p.into, Command::MergeBack { source: p.thread.clone(), turn: p.turn })?;
        Ok(MergeBackResult { seq: self.runner.seq_of(&p.into, &events)?, thread: self.runner.state(&p.into)?, source: p.thread })
    }
}
