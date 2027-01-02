use super::book::ScheduleBook;
use super::failure::Failure;
use crate::domain;
use agent_api_schedules::{watch, MutationResult};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Turns a schedule on or off; one that is so already is left as it is.
pub struct SwitchSchedule {
    pub id: String,
    pub enabled: bool,
}

impl Message for SwitchSchedule {
    type Output = MutationResult;
    type Error = Failure;
}

pub struct SwitchScheduleHandler {
    book: Arc<ScheduleBook>,
}

impl SwitchScheduleHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<SwitchSchedule> for SwitchScheduleHandler {
    async fn handle(&self, SwitchSchedule { id, enabled }: SwitchSchedule) -> Result<MutationResult, Failure> {
        let now = self.book.clock.now_ms();
        self.book.edit(|all, pending| {
            let stored = all.iter_mut().find(|s| s.task.id == id).ok_or_else(|| Failure::not_found(&id))?;
            if stored.task.enabled != enabled {
                stored.task.enabled = enabled;
                stored.task.updated_at_ms = now;
                stored.task.next_run_ms = if enabled { domain::next_run(&stored.task.schedule, now) } else { None };
                let (shown, what) = (stored.task.clone(), if enabled { watch::change::ENABLED } else { watch::change::DISABLED });
                pending.push(Box::new(move |seq| watch::changed_event(seq, &id, what, Some(&shown))));
            }
            Ok(MutationResult { task: stored.task.clone(), webhook_token: None })
        })
    }
}
