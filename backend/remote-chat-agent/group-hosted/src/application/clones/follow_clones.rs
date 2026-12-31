use super::Clones;
use crate::application::refusal::Refused;
use agent_api_hosted::{self as api, clone::SubscribeParams};
use rca_agent_core::{EventSink, Following};
use serde_json::{json, Value};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Opens the stream of a workspace's clones: the log after `after_seq` and then each new entry sent to `sink` until the peer goes.
pub struct FollowClones {
    pub params: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowClones {
    /// Where the numbering stands, and the stream to run once that is answered.
    type Output = (Value, Following);
    type Error = Refused;
}

pub struct FollowClonesHandler {
    clones: Arc<Clones>,
}

impl FollowClonesHandler {
    pub fn new(clones: Arc<Clones>) -> Self {
        Self { clones }
    }
}

impl Handler<FollowClones> for FollowClonesHandler {
    async fn handle(&self, FollowClones { params: p, sink }: FollowClones) -> Result<(Value, Following), Refused> {
        let answer = json!({"workspace": p.workspace, "seq": p.after_seq});
        let topic = format!("hosted/{}/clones", p.workspace);
        let (clones, workspace, mut seen) = (self.clones.clone(), p.workspace, p.after_seq);
        let mut changed = clones.changed();
        let job = Box::pin(async move {
            loop {
                for (seq, e) in clones.since(&workspace, seen) {
                    if !sink.send_replay(&api::clone_event(seq, &workspace, &e.clone, e.state, &e.repo, e.detail)).await {
                        return;
                    }
                    seen = seq;
                }
                if changed.changed().await.is_err() {
                    return;
                }
            }
        });
        Ok((answer, Following { topic, job }))
    }
}
