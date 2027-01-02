use super::previews::Previews;
use agent_api_preview::watch::{SubscribeParams, SubscribeResult, TOPIC};
use rca_agent_core::{EventSink, Following};
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Follows every change to the tabs until the peer is gone or falls behind the retained tail.
pub struct FollowTabs {
    pub params: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowTabs {
    /// Where the stream stands, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Infallible;
}

pub struct FollowTabsHandler {
    previews: Arc<Previews>,
}

impl FollowTabsHandler {
    pub fn new(previews: Arc<Previews>) -> Self {
        Self { previews }
    }
}

impl Handler<FollowTabs> for FollowTabsHandler {
    async fn handle(&self, FollowTabs { params: p, sink }: FollowTabs) -> Result<(SubscribeResult, Following), Infallible> {
        let opened = self.previews.open_stream(p.epoch.as_deref(), p.after_seq);
        let previews = self.previews.clone();
        let (mut changes, mut after) = (opened.changes, opened.from);
        let job = Box::pin(async move {
            loop {
                let slice = previews.since(after);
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
