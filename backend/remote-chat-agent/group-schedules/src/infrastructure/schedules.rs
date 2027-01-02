//! The schedules as the service holds them: the use cases over one book.
use crate::application::answer_webhook::{AnswerWebhook, AnswerWebhookHandler, WebhookRefusal};
use crate::application::book::{ScheduleBook, KEEP};
use crate::application::delete_schedule::{DeleteSchedule, DeleteScheduleHandler};
use crate::application::failure::Failure;
use crate::application::follow_schedules::{FollowSchedules, FollowSchedulesHandler};
use crate::application::list_runs::{ListRuns, ListRunsHandler};
use crate::application::list_schedules::{ListSchedules, ListSchedulesHandler};
use crate::application::ports::{Clock, Ids, ScheduleStore, TurnTrigger};
use crate::application::recover_runs::{RecoverRuns, RecoverRunsHandler};
use crate::application::rotate_webhook_token::{RotateWebhookToken, RotateWebhookTokenHandler};
use crate::application::run_schedule::{RunSchedule, RunScheduleHandler};
use crate::application::save_schedule::{SaveSchedule, SaveScheduleHandler};
use crate::application::start_due_runs::{StartDueRuns, StartDueRunsHandler};
use crate::application::switch_schedule::{SwitchSchedule, SwitchScheduleHandler};
use crate::domain::Request;
use agent_api_schedules::RunView;
use std::sync::Arc;
use use_case::{blocking, UseCase};

pub struct Schedules {
    book: Arc<ScheduleBook>,
    answer_webhook: UseCase<AnswerWebhook>,
    pub(crate) delete: UseCase<DeleteSchedule>,
    pub(crate) follow: UseCase<FollowSchedules>,
    pub(crate) list: UseCase<ListSchedules>,
    pub(crate) list_runs: UseCase<ListRuns>,
    pub(crate) rotate_token: UseCase<RotateWebhookToken>,
    pub(crate) run_now: UseCase<RunSchedule>,
    pub(crate) save: UseCase<SaveSchedule>,
    pub(crate) switch: UseCase<SwitchSchedule>,
    start_due: UseCase<StartDueRuns>,
}

impl Schedules {
    /// `base` is the `seq` the stream counts on from: above any an earlier run of the service gave out.
    pub fn new(store: Arc<dyn ScheduleStore>, clock: Arc<dyn Clock>, ids: Arc<dyn Ids>, trigger: Arc<dyn TurnTrigger>, base: u64) -> Arc<Schedules> {
        Arc::new(Schedules::over(Arc::new(ScheduleBook::new(store, clock, ids, trigger, base, KEEP))))
    }

    pub(crate) fn over(book: Arc<ScheduleBook>) -> Schedules {
        Schedules {
            answer_webhook: UseCase::bind(AnswerWebhookHandler::new(book.clone())),
            delete: UseCase::bind(DeleteScheduleHandler::new(book.clone())),
            follow: UseCase::bind(FollowSchedulesHandler::new(book.clone())),
            list: UseCase::bind(ListSchedulesHandler::new(book.clone())),
            list_runs: UseCase::bind(ListRunsHandler::new(book.clone())),
            rotate_token: UseCase::bind(RotateWebhookTokenHandler::new(book.clone())),
            run_now: UseCase::bind(RunScheduleHandler::new(book.clone())),
            save: UseCase::bind(SaveScheduleHandler::new(book.clone())),
            start_due: UseCase::bind(StartDueRunsHandler::new(book.clone())),
            switch: UseCase::bind(SwitchScheduleHandler::new(book.clone())),
            book,
        }
    }

    /// Fails what a crash left `running`: how many were.
    pub fn recover(&self) -> Result<usize, Failure> {
        blocking::UseCase::bind(RecoverRunsHandler::new(self.book.clone())).run(RecoverRuns)
    }

    /// Starts what is due by the clock: how many turns began, none when the schedules cannot be read.
    pub async fn tick(&self) -> usize {
        self.start_due.run(StartDueRuns).await.unwrap_or_default()
    }

    pub async fn webhook(&self, id: &str, token: &str, request: Request) -> Result<RunView, WebhookRefusal> {
        self.answer_webhook.run(AnswerWebhook { id: id.into(), token: token.into(), request }).await
    }
}
