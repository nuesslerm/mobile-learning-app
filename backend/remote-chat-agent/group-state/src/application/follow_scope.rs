use super::hub::StateHub;
use agent_api_state::watch::SubscribeResult;
use rca_agent_core::{EventSink, Following};
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Opens the stream of a scope: its values now, and then each write to it sent to `sink` until the peer is gone or falls behind the retained tail.
pub struct FollowScope {
    pub scope: String,
    pub after_seq: Option<u64>,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowScope {
    /// What to answer, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Infallible;
}

pub struct FollowScopeHandler {
    hub: Arc<StateHub>,
}

impl FollowScopeHandler {
    pub fn new(hub: Arc<StateHub>) -> Self {
        Self { hub }
    }
}

impl Handler<FollowScope> for FollowScopeHandler {
    async fn handle(&self, FollowScope { scope, after_seq, sink }: FollowScope) -> Result<(SubscribeResult, Following), Infallible> {
        let opened = self.hub.open(&scope, after_seq);
        let hub = self.hub.clone();
        let (mut changes, mut after) = (opened.changes, opened.from);
        let topic = format!("state/{scope}");
        let job = Box::pin(async move {
            loop {
                let slice = hub.since(&scope, after);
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
        Ok((opened.result, Following { topic, job }))
    }
}
