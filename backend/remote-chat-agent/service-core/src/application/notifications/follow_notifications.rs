use agent_api_service::notifications::{self as api, SubscribeParams, SubscribeResult};
use rca_agent_core::{EventSink, Following};
use std::convert::Infallible;
use std::sync::Arc;
use super::Journal;
use use_case::{Handler, Message};

/// Follows the journal from where the caller asks to resume, or from now with `reset` when that cannot be honoured.
pub struct FollowNotifications {
    pub asked: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowNotifications {
    /// Where the stream starts, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Infallible;
}

pub struct FollowNotificationsHandler {
    journal: Arc<Journal>,
}

impl FollowNotificationsHandler {
    pub fn new(journal: Arc<Journal>) -> Self {
        Self { journal }
    }
}

impl Handler<FollowNotifications> for FollowNotificationsHandler {
    async fn handle(&self, FollowNotifications { asked, sink }: FollowNotifications) -> Result<(SubscribeResult, Following), Infallible> {
        let (seq, from, reset) = self.journal.open(asked.after_seq, asked.epoch.as_deref());
        let journal = self.journal.clone();
        let mut changes = journal.log().changed.subscribe();
        let answer = SubscribeResult { topic: api::TOPIC.into(), epoch: journal.epoch.clone(), seq, reset };
        let job = Box::pin(async move {
            let mut after = from;
            loop {
                let (entries, lost) = journal.after(after);
                if lost {
                    return;
                }
                for entry in &entries {
                    after = entry.seq;
                    if !sink.send_replay(&api::posted_event(entry)).await {
                        return;
                    }
                }
                if entries.is_empty() && changes.changed().await.is_err() {
                    return;
                }
            }
        });
        Ok((answer, Following { topic: api::TOPIC.into(), job }))
    }
}
