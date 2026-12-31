use agent_api_agent::lifecycle::{code, message, LaunchParams, LaunchResult};
use crate::application::ports::engine::NewThread;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use crate::application::runner::{Known, TurnInput};
use std::sync::Arc;
use use_case::{Handler, Message};

/// A thread and its first turn in one call. The turn is checked before the thread exists, so one that cannot start leaves no thread behind.
pub struct LaunchThread(pub LaunchParams);

impl Message for LaunchThread {
    type Output = LaunchResult;
    type Error = Refusal;
}

pub struct LaunchThreadHandler {
    runner: Arc<TurnRunner>,
}

impl LaunchThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<LaunchThread> for LaunchThreadHandler {
    async fn handle(&self, LaunchThread(p): LaunchThread) -> Result<LaunchResult, Refusal> {
        if p.attachments.as_ref().is_some_and(|ids| !ids.is_empty()) {
            return Err(Refusal::invalid("attachments are placed by turn.start only: send this message as a turn, or without them"));
        }
        let thread = p.thread.clone().unwrap_or_else(|| self.runner.engine().new_id());
        if self.runner.engine().get(&thread)?.is_some() {
            return Err(Refusal::new(code::THREAD_EXISTS, message::thread_exists(&thread)));
        }
        let input = TurnInput { workspace: p.workspace.clone(), driver: p.driver.clone(), model: p.model.clone(), prompt: p.prompt.clone(), runtime_mode: p.runtime_mode.clone(), interaction_mode: p.interaction_mode.clone(), provider_events: false, goal_objective: None, resume_goal: false, goal_control: None, reasoning_effort: None, fast_mode: None };
        let prepared = self.runner.prepare(&thread, &Known::default(), None, input)?;
        let title = p.title.clone().unwrap_or_else(|| "New thread".into());
        let view = self.runner.engine().create(NewThread { id: thread.clone(), title, workspace: Some(p.workspace), driver: Some(p.driver), model: p.model })?;
        let turn = prepared.launch().await?;
        Ok(LaunchResult { thread: self.runner.thread(&view.id).unwrap_or(view), turn })
    }
}
