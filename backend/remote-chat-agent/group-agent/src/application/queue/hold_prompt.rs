use agent_api_agent::queue::{EditHoldAction, EditHoldParams, EditHoldResult, EditHoldStatus};
use crate::application::edit_holds::EDIT_HOLD_MS;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use std::time::Duration;
use use_case::{Handler, Message};

/// Holds a queued prompt for who edits it, renews that hold, or releases it.
pub struct HoldPrompt(pub EditHoldParams);

impl Message for HoldPrompt {
    type Output = EditHoldResult;
    type Error = Refusal;
}

pub struct HoldPromptHandler {
    runner: Arc<TurnRunner>,
}

impl HoldPromptHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<HoldPrompt> for HoldPromptHandler {
    async fn handle(&self, HoldPrompt(p): HoldPrompt) -> Result<EditHoldResult, Refusal> {
        let mut edits = self.runner.edit_holds();
        if p.action == EditHoldAction::Release {
            let released = edits.release(&p);
            drop(edits);
            if released {
                self.runner.start_next_later(&p.thread);
            }
            return Ok(EditHoldResult { status: EditHoldStatus::Released, prompt: None, lease_duration_ms: None });
        }
        let (_, items) = self.runner.queue(&p.thread)?;
        let Some(item) = items.into_iter().find(|item| item.item == p.item) else {
            return Ok(EditHoldResult { status: EditHoldStatus::Gone, prompt: None, lease_duration_ms: None });
        };
        let status = edits.hold(&p, &item.prompt);
        let held = status == EditHoldStatus::Held;
        drop(edits);
        if held {
            self.runner.wake_queue_after(&p.thread, Duration::from_millis(EDIT_HOLD_MS));
        }
        Ok(EditHoldResult { status, prompt: held.then_some(item.prompt), lease_duration_ms: held.then_some(EDIT_HOLD_MS) })
    }
}
