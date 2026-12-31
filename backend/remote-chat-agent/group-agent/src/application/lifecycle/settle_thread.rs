use agent_api_agent::lifecycle::{SettleParams, SettleResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct SettleThread(pub SettleParams);

impl Message for SettleThread {
    type Output = SettleResult;
    type Error = Refusal;
}

pub struct SettleThreadHandler {
    runner: Arc<TurnRunner>,
}

impl SettleThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<SettleThread> for SettleThreadHandler {
    async fn handle(&self, SettleThread(p): SettleThread) -> Result<SettleResult, Refusal> {
        let events = self.runner.decide(&p.thread, Command::Settle { state: p.state, until_ms: p.until_ms, at_ms: p.at_ms })?;
        Ok(SettleResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: self.runner.state(&p.thread)? })
    }
}
