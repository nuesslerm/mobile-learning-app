use super::book::ScheduleBook;
use super::failure::Failure;
use agent_api_schedules::TaskView;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Every schedule, oldest first.
pub struct ListSchedules;

impl Message for ListSchedules {
    type Output = Vec<TaskView>;
    type Error = Failure;
}

pub struct ListSchedulesHandler {
    book: Arc<ScheduleBook>,
}

impl ListSchedulesHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<ListSchedules> for ListSchedulesHandler {
    async fn handle(&self, _: ListSchedules) -> Result<Vec<TaskView>, Failure> {
        self.book.tasks()
    }
}
