use super::book::ScheduleBook;
use super::failure::Failure;
use agent_api_schedules::{RunNowResult, RunSource};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Starts the schedule's turn now, whether it is enabled or not.
pub struct RunSchedule {
    pub id: String,
}

impl Message for RunSchedule {
    type Output = RunNowResult;
    type Error = Failure;
}

pub struct RunScheduleHandler {
    book: Arc<ScheduleBook>,
}

impl RunScheduleHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<RunSchedule> for RunScheduleHandler {
    async fn handle(&self, RunSchedule { id }: RunSchedule) -> Result<RunNowResult, Failure> {
        let stored = self.book.stored(&id)?;
        let run = self.book.fire(&stored.task, RunSource::Manual, None).await?;
        Ok(RunNowResult { task: self.book.stored(&id).map_or(stored.task, |s| s.task), run })
    }
}
