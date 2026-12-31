use super::book::{webhook_view, ScheduleBook};
use super::failure::Failure;
use agent_api_schedules::{code, message, watch, MutationResult};
use rca_agent_core::token_digest;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Gives a webhook schedule a new token, shown once; the old one stops working.
pub struct RotateWebhookToken {
    pub id: String,
}

impl Message for RotateWebhookToken {
    type Output = MutationResult;
    type Error = Failure;
}

pub struct RotateWebhookTokenHandler {
    book: Arc<ScheduleBook>,
}

impl RotateWebhookTokenHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<RotateWebhookToken> for RotateWebhookTokenHandler {
    async fn handle(&self, RotateWebhookToken { id }: RotateWebhookToken) -> Result<MutationResult, Failure> {
        let now = self.book.clock.now_ms();
        self.book.edit(|all, pending| {
            let stored = all.iter_mut().find(|s| s.task.id == id).ok_or_else(|| Failure::not_found(&id))?;
            if !stored.task.schedule.is_webhook() {
                return Err(Failure { code: code::NOT_A_WEBHOOK.into(), message: message::not_a_webhook(&id) });
            }
            let token = self.book.ids.token();
            stored.token_digest = Some(token_digest(&token));
            stored.task.updated_at_ms = now;
            stored.task.webhook = webhook_view(stored);
            let shown = stored.task.clone();
            pending.push(Box::new(move |seq| watch::changed_event(seq, &id, watch::change::TOKEN_ROTATED, Some(&shown))));
            Ok(MutationResult { task: stored.task.clone(), webhook_token: Some(token) })
        })
    }
}
