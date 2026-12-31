use super::book::ScheduleBook;
use super::failure::Failure;
use agent_api_schedules::RunView;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The runs kept of one schedule, or of every schedule: newest first by when each began, then by id.
pub struct ListRuns {
    pub schedule: Option<String>,
}

impl Message for ListRuns {
    type Output = Vec<RunView>;
    type Error = Failure;
}

pub struct ListRunsHandler {
    book: Arc<ScheduleBook>,
}

impl ListRunsHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<ListRuns> for ListRunsHandler {
    async fn handle(&self, ListRuns { schedule }: ListRuns) -> Result<Vec<RunView>, Failure> {
        let mut runs: Vec<RunView> = match schedule {
            Some(id) => self.book.stored(&id)?.runs,
            None => self.book.all()?.into_iter().flat_map(|s| s.runs).collect(),
        };
        runs.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| a.run.cmp(&b.run)));
        Ok(runs)
    }
}
