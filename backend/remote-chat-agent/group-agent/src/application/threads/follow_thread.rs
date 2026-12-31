use agent_api_agent::{SubscribeParams, SubscribeResult};
use agent_api_proto::thread_topic;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use rca_agent_core::{EventSink, Following};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Follows a thread from after a `seq`: the replay, then each new event.
pub struct FollowThread {
    pub params: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowThread {
    /// Where the replay ends, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Refusal;
}

pub struct FollowThreadHandler {
    runner: Arc<TurnRunner>,
}

impl FollowThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<FollowThread> for FollowThreadHandler {
    async fn handle(&self, FollowThread { params: p, sink }: FollowThread) -> Result<(SubscribeResult, Following), Refusal> {
        let subscription = self.runner.engine().follow(&p.thread, p.after_seq)?.ok_or_else(|| Refusal::not_found(&p.thread))?;
        let result = SubscribeResult::new(&p.thread, p.after_seq, subscription.last_seq);
        let job = Box::pin(async move {
            for event in &subscription.replay {
                if !sink.send_replay(event).await {
                    return;
                }
            }
            let mut live = subscription.live;
            while let Some(event) = live.next().await {
                if !sink.send(&event) {
                    return;
                }
            }
        });
        Ok((result, Following { topic: thread_topic(&p.thread), job }))
    }
}
