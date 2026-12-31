use super::book::ScheduleBook;
use super::failure::Failure;
use crate::domain;
use agent_api_schedules::{RunSource, RunState};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Starts every schedule that is due by the clock. A due schedule is moved on before its turn starts, so a slow start is not started twice, and
/// one whose previous turn still runs is skipped (and recorded as skipped).
pub struct StartDueRuns;

impl Message for StartDueRuns {
    /// How many turns began.
    type Output = usize;
    type Error = Failure;
}

pub struct StartDueRunsHandler {
    book: Arc<ScheduleBook>,
}

impl StartDueRunsHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<StartDueRuns> for StartDueRunsHandler {
    async fn handle(&self, _: StartDueRuns) -> Result<usize, Failure> {
        let now = self.book.clock.now_ms();
        let due = self.book.edit(|all, _| {
            let mut due = Vec::new();
            for s in all.iter_mut().filter(|s| s.task.enabled && s.task.next_run_ms.is_some_and(|at| at <= now)) {
                s.task.next_run_ms = domain::next_run(&s.task.schedule, now);
                due.push(s.task.clone());
            }
            Ok(due)
        })?;
        let mut began = 0;
        for task in due {
            if self.book.fire(&task, RunSource::Timer, None).await.is_ok_and(|run| run.state == RunState::Started) {
                began += 1;
            }
        }
        Ok(began)
    }
}
