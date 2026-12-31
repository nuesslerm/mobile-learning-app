use super::book::ScheduleBook;
use super::failure::Failure;
use agent_api_schedules::{watch, DeleteResult};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Drops a schedule and its kept runs.
pub struct DeleteSchedule {
    pub id: String,
}

impl Message for DeleteSchedule {
    type Output = DeleteResult;
    type Error = Failure;
}

pub struct DeleteScheduleHandler {
    book: Arc<ScheduleBook>,
}

impl DeleteScheduleHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<DeleteSchedule> for DeleteScheduleHandler {
    async fn handle(&self, DeleteSchedule { id }: DeleteSchedule) -> Result<DeleteResult, Failure> {
        self.book.edit(|all, pending| {
            let at = all.iter().position(|s| s.task.id == id).ok_or_else(|| Failure::not_found(&id))?;
            all.remove(at);
            let gone = id.clone();
            pending.push(Box::new(move |seq| watch::changed_event(seq, &gone, watch::change::DELETED, None)));
            Ok(())
        })?;
        Ok(DeleteResult { id })
    }
}
