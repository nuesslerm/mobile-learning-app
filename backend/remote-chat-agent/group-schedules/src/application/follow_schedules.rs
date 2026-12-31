use super::book::ScheduleBook;
use super::failure::Failure;
use agent_api_schedules::watch::{SubscribeResult, TOPIC};
use rca_agent_core::{EventSink, Following};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Follows the changes to the schedules and their runs until the peer is gone or falls behind the retained tail.
pub struct FollowSchedules {
    pub after_seq: Option<u64>,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowSchedules {
    /// The schedules as they are, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Failure;
}

pub struct FollowSchedulesHandler {
    book: Arc<ScheduleBook>,
}

impl FollowSchedulesHandler {
    pub fn new(book: Arc<ScheduleBook>) -> Self {
        Self { book }
    }
}

impl Handler<FollowSchedules> for FollowSchedulesHandler {
    async fn handle(&self, FollowSchedules { after_seq, sink }: FollowSchedules) -> Result<(SubscribeResult, Following), Failure> {
        let opened = self.book.open(after_seq)?;
        let book = self.book.clone();
        let (mut changes, mut after) = (opened.changes, opened.from);
        let job = Box::pin(async move {
            loop {
                let slice = book.since(after);
                if slice.lost {
                    return;
                }
                for event in &slice.events {
                    after = event.seq;
                    if !sink.send_replay(event).await {
                        return;
                    }
                }
                if slice.events.is_empty() && changes.changed().await.is_err() {
                    return;
                }
            }
        });
        Ok((opened.result, Following { topic: TOPIC.into(), job }))
    }
}
