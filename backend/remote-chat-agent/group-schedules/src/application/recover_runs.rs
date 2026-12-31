use super::book::ScheduleBook;
use super::failure::Failure;
use super::ports::Stored;
use agent_api_schedules::{RunState, RunStatus};
use std::sync::Arc;
use use_case::blocking::{Handler, Message};

/// A schedule a crash left `running` ended with the service: it is failed, so the clock can start it again.
pub struct RecoverRuns;

impl Message for RecoverRuns {
    /// How many were.
    type Output = usize;
    type Error = Failure;
}

pub struct RecoverRunsHandler {
    book: Arc<ScheduleBook>,
}

impl RecoverRunsHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<RecoverRuns> for RecoverRunsHandler {
    fn handle(&mut self, _: RecoverRuns) -> Result<usize, Failure> {
        self.book.edit(|all, _| {
            let stale: Vec<&mut Stored> = all.iter_mut().filter(|s| s.task.last_run_status == RunStatus::Running).collect();
            let count = stale.len();
            for s in stale {
                let error = "the service restarted while the turn ran".to_string();
                for run in s.runs.iter_mut().filter(|r| r.state == RunState::Started) {
                    (run.state, run.error) = (RunState::Failed, Some(error.clone()));
                }
                s.task.last_run_status = RunStatus::Failed;
                s.task.last_run_error = Some(error);
            }
            Ok(count)
        })
    }
}
