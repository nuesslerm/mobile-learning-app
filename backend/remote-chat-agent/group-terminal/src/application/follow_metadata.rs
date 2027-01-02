use super::refusal::Refusal;
use super::terminals::Terminals;
use agent_api_terminal::{SubscribeParams, SubscribeResult};
use rca_agent_core::{EventSink, Following};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Follows what changes about the terminals of a workspace (not their output), until the peer is gone or falls behind the retained tail.
pub struct FollowMetadata {
    pub params: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowMetadata {
    /// The terminals as they are, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Refusal;
}

pub struct FollowMetadataHandler {
    terminals: Arc<Terminals>,
}

impl FollowMetadataHandler {
    pub fn new(terminals: Arc<Terminals>) -> Self {
        Self { terminals }
    }
}

impl Handler<FollowMetadata> for FollowMetadataHandler {
    async fn handle(&self, FollowMetadata { params: p, sink }: FollowMetadata) -> Result<(SubscribeResult, Following), Refusal> {
        if self.terminals.executors.get(&p.workspace).is_some() {
            self.terminals.adopt(&p.workspace).await?;
        }
        let meta = self.terminals.meta(&p.workspace);
        let seq = meta.seq();
        let reset = p.after_seq.is_some_and(|after| meta.since(after).lost);
        let mut after = match p.after_seq {
            Some(after) if !reset && after <= seq => after,
            _ => seq,
        };
        let topic = format!("terminal/{}/metadata", p.workspace);
        let answer = SubscribeResult { terminals: self.terminals.infos(&p.workspace), workspace: p.workspace, seq, reset };
        let mut changes = meta.watch();
        let job = Box::pin(async move {
            loop {
                let slice = meta.since(after);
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
        Ok((answer, Following { topic, job }))
    }
}
