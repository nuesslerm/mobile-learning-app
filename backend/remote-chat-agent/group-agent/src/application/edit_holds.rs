//! The queued prompts a person is editing, each held for its editor for a while: a held prompt is not started.
use agent_api_agent::queue::{EditHoldAction, EditHoldParams, EditHoldStatus};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub(crate) const EDIT_HOLD_MS: u64 = 30_000;

struct EditHold {
    owner: String,
    expires: Instant,
}

#[derive(Default)]
pub(crate) struct EditHolds(HashMap<String, HashMap<String, EditHold>>);

impl EditHolds {
    pub(crate) fn prune(&mut self) {
        let now = Instant::now();
        self.0.retain(|_, holds| {
            holds.retain(|_, hold| hold.expires > now);
            !holds.is_empty()
        });
    }

    pub(crate) fn holds(&self, thread: &str, item: &str) -> bool {
        self.0.get(thread).is_some_and(|holds| holds.contains_key(item))
    }

    pub(crate) fn release(&mut self, p: &EditHoldParams) -> bool {
        let Some(holds) = self.0.get_mut(&p.thread) else { return false };
        if holds.get(&p.item).is_none_or(|hold| hold.owner != p.edit) {
            return false;
        }
        holds.remove(&p.item);
        true
    }

    pub(crate) fn hold(&mut self, p: &EditHoldParams, prompt: &str) -> EditHoldStatus {
        let current = self.0.get(&p.thread).and_then(|holds| holds.get(&p.item));
        let owns = current.is_some_and(|hold| hold.owner == p.edit);
        if p.action == EditHoldAction::Renew && !owns {
            return EditHoldStatus::Expired;
        }
        if p.action == EditHoldAction::Acquire && (p.expected_prompt.as_deref() != Some(prompt) || (current.is_some() && !owns)) {
            return EditHoldStatus::Changed;
        }
        self.0.entry(p.thread.clone()).or_default().insert(p.item.clone(), EditHold {
            owner: p.edit.clone(),
            expires: Instant::now() + Duration::from_millis(EDIT_HOLD_MS),
        });
        EditHoldStatus::Held
    }
}
