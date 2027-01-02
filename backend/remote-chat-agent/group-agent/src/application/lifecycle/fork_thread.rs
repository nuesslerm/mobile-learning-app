use agent_api_agent::lifecycle::{ForkParams, ForkResult};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct ForkThread(pub ForkParams);

impl Message for ForkThread {
    type Output = ForkResult;
    type Error = Refusal;
}

pub struct ForkThreadHandler {
    runner: Arc<TurnRunner>,
}

impl ForkThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ForkThread> for ForkThreadHandler {
    async fn handle(&self, ForkThread(p): ForkThread) -> Result<ForkResult, Refusal> {
        let fork = p.fork.clone().unwrap_or_else(|| self.runner.engine().new_id());
        let events = self.runner.decide(&fork, Command::Fork { source: p.thread.clone(), turn: p.turn, title: p.title })?;
        let turns = events.iter().find(|e| e.kind == "thread.forked").and_then(|e| e.data.get("turns")).and_then(Value::as_array).map(|all| all.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        Ok(ForkResult { seq: self.runner.seq_of(&fork, &events)?, thread: self.runner.state(&fork)?, source: p.thread, turns })
    }
}
