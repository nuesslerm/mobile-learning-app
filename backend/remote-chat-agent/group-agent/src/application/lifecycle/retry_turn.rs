use agent_api_agent::lifecycle::{RetryParams, RetryResult};
use agent_api_agent::queue;
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::runner::{Known, TurnInput};
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Runs the prompt of a failed turn again as a new turn of the thread's own defaults. The workspace and driver are checked before the engine
/// decides, so a retry that cannot run records nothing.
pub struct RetryTurn(pub RetryParams);

impl Message for RetryTurn {
    type Output = RetryResult;
    type Error = Refusal;
}

pub struct RetryTurnHandler {
    runner: Arc<TurnRunner>,
}

impl RetryTurnHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<RetryTurn> for RetryTurnHandler {
    async fn handle(&self, RetryTurn(p): RetryTurn) -> Result<RetryResult, Refusal> {
        let view = self.runner.thread(&p.thread)?;
        let (Some(workspace), Some(driver)) = (view.workspace.clone(), view.driver.clone()) else {
            return Err(Refusal::new(queue::code::NO_DEFAULTS, queue::message::no_defaults(&p.thread)));
        };
        let turn = format!("turn-{}", self.runner.engine().new_id());
        let input = TurnInput { workspace, driver, model: None, prompt: String::new(), runtime_mode: None, interaction_mode: None, provider_events: false, goal_objective: None, resume_goal: false, goal_control: None, reasoning_effort: None, fast_mode: None };
        let mut prepared = self.runner.prepare(&p.thread, &Known::of(&view), Some(turn.clone()), input)?;
        let events = self.runner.decide(&p.thread, Command::Retry { turn: p.turn.clone(), new_turn: turn.clone() })?;
        let prompt = events.first().and_then(|e| e.data.get("prompt")).and_then(Value::as_str).unwrap_or_default().to_string();
        prepared.say(&prompt);
        let seq = self.runner.seq_of(&p.thread, &events)?;
        prepared.launch().await?;
        Ok(RetryResult { thread: p.thread, turn, retry_of: p.turn, seq })
    }
}
