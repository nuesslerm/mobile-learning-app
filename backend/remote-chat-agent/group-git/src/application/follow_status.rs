use super::refusal::{aimed, Refusal};
use agent_api_git::{self as api, SubscribeParams};
use rca_agent_core::{EventSink, Following};
use rca_exec_channel::Executors;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::mpsc;
use use_case::{Handler, Message};

/// Opens the stream of a workspace's git status: the executor's `git_watch` relayed to `sink` as `git.status` events until the peer or the
/// executor goes, which ends the watch at the executor (the call is dropped).
pub struct FollowStatus {
    pub params: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowStatus {
    /// Where the numbering stands, and the stream to run once that is answered.
    type Output = (Value, Following);
    type Error = Refusal;
}

pub struct FollowStatusHandler {
    executors: Arc<dyn Executors>,
}

impl FollowStatusHandler {
    pub fn new(executors: Arc<dyn Executors>) -> Self {
        Self { executors }
    }
}

impl Handler<FollowStatus> for FollowStatusHandler {
    async fn handle(&self, FollowStatus { params: p, sink }: FollowStatus) -> Result<(Value, Following), Refusal> {
        let mut args = json!({});
        if let Some(interval) = p.interval_ms {
            args["interval_ms"] = json!(interval);
        }
        let (channel, args) = aimed(self.executors.as_ref(), &p.workspace, args)?;
        let answer = json!({"workspace": p.workspace, "seq": p.after_seq});
        let topic = format!("git/{}/status", p.workspace);
        let job = Box::pin(async move {
            let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
            let call = channel.call_with_events(exec_git::GIT_WATCH, args, tx);
            tokio::pin!(call);
            let mut seq = p.after_seq;
            loop {
                tokio::select! {
                    Some(raw) = rx.recv() => {
                        let Some(status) = raw.get("status") else { continue };
                        seq += 1;
                        if !sink.send_replay(&api::status_event(seq, &p.workspace, status)).await {
                            return;
                        }
                    }
                    _ = &mut call => return,
                }
            }
        });
        Ok((answer, Following { topic, job }))
    }
}
