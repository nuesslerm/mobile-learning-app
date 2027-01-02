use super::book::ScheduleBook;
use super::ports::Refusal;
use crate::domain::{self, Request};
use agent_api_schedules::{watch, RunSource, RunView};
use rca_agent_core::token_digest;
use std::sync::Arc;
use use_case::{Handler, Message};

#[derive(Debug, Clone, PartialEq)]
pub enum WebhookRefusal {
    /// The token is not the schedule's, or the schedule is no webhook, or none has the id: the caller is told no more than that.
    Rejected,
    Disabled,
    /// The token was right and the turn could not begin.
    Failed(Refusal),
}

/// A request to the webhook of a schedule. The caller learns only whether it was let in; every request is an event.
pub struct AnswerWebhook {
    pub id: String,
    pub token: String,
    pub request: Request,
}

impl Message for AnswerWebhook {
    /// The run that began.
    type Output = RunView;
    type Error = WebhookRefusal;
}

pub struct AnswerWebhookHandler {
    book: Arc<ScheduleBook>,
}

impl AnswerWebhookHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<AnswerWebhook> for AnswerWebhookHandler {
    async fn handle(&self, AnswerWebhook { id, token, request }: AnswerWebhook) -> Result<RunView, WebhookRefusal> {
        let now = self.book.clock.now_ms();
        let presented = token_digest(&token);
        let found = self.book.stored(&id).ok().filter(|s| s.task.schedule.is_webhook());
        let kept = found.as_ref().and_then(|s| s.token_digest.clone()).unwrap_or_else(|| "0".repeat(presented.len()));
        let known = domain::digests_equal(&presented, &kept);
        let announce = |what: &'static str| {
            let id = id.clone();
            self.book.announce(Box::new(move |seq| watch::webhook_event(seq, &id, what, now)));
        };
        let Some(stored) = found.filter(|_| known) else {
            announce(watch::outcome::REJECTED);
            return Err(WebhookRefusal::Rejected);
        };
        if !stored.task.enabled {
            announce(watch::outcome::DISABLED);
            return Err(WebhookRefusal::Disabled);
        }
        announce(watch::outcome::ACCEPTED);
        let prompt = domain::render(&stored.task.prompt, &request);
        self.book.fire(&stored.task, RunSource::Webhook, Some(prompt)).await.map_err(|failure| WebhookRefusal::Failed(Refusal { code: failure.code, message: failure.message }))
    }
}
