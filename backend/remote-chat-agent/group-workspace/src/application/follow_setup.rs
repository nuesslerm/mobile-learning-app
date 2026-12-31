use super::relay::Refusal;
use super::setup::Runs;
use agent_api_workspace::worktrees::{SubscribeParams, SubscribeResult};
use rca_agent_core::{EventSink, Following};
use rca_exec_channel::Executors;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Opens the stream of a worktree's setup: the recorded events after `after_seq` and then each new one sent to `sink`, until the setup finished.
pub struct FollowSetup {
    pub params: SubscribeParams,
    pub sink: Arc<dyn EventSink>,
}

impl Message for FollowSetup {
    /// Where the replay ends, and the stream to run once that is answered.
    type Output = (SubscribeResult, Following);
    type Error = Refusal;
}

pub struct FollowSetupHandler {
    executors: Arc<dyn Executors>,
    runs: Arc<Runs>,
}

impl FollowSetupHandler {
    pub fn new(executors: Arc<dyn Executors>, runs: Arc<Runs>) -> Self {
        Self { executors, runs }
    }
}

impl Handler<FollowSetup> for FollowSetupHandler {
    async fn handle(&self, FollowSetup { params: p, sink }: FollowSetup) -> Result<(SubscribeResult, Following), Refusal> {
        let run = self.runs.of(self.executors.as_ref(), &p.workspace)?;
        let mut changes = run.watch();
        let answer = SubscribeResult { workspace: p.workspace.clone(), after_seq: p.after_seq, last_seq: run.last_seq(), running: run.running() };
        let topic = format!("worktree/{}/setup", p.workspace);
        let job = Box::pin(async move {
            let mut after = p.after_seq;
            loop {
                let slice = run.since(after);
                for event in &slice.events {
                    after = event.seq;
                    if !sink.send_replay(event).await {
                        return;
                    }
                }
                if slice.finished && slice.events.is_empty() {
                    return;
                }
                if slice.events.is_empty() && changes.changed().await.is_err() {
                    return;
                }
            }
        });
        Ok((answer, Following { topic, job }))
    }
}
