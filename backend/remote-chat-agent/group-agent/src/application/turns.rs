//! The turns in flight: which thread runs which turn, whether it was asked to stop or to go on with another prompt, and the task that follows a CLI into the log.
use agent_api_agent::{lifecycle::{events::CheckpointPhase, LifecycleEvent}, FinishReason, ThreadEvent};
use crate::application::checkpoint;
use crate::application::runner::TurnRunner;
use crate::domain::neutral::{Calls, EXECUTOR_GONE};
use exec_git::vcs::{Checkpointed, DiffFile};
use rca_cli_driver::domain::{Driver, ExecEvent};
use rca_exec_channel::remote::{ExecutorChannel, RemoteError};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

struct Running {
    turn: String,
    interrupted: bool,
    /// A `thread.detach` ran during the turn, so the conversation the CLI announced is not the thread's to keep.
    detached: bool,
}

/// The turns running now, by thread.
#[derive(Default)]
pub struct InFlight {
    turns: Mutex<HashMap<String, Running>>,
}

impl InFlight {
    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<String, Running>> {
        self.turns.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Takes the thread for `turn`, or none when it already runs one. The claim gives the thread back when it is dropped.
    pub(crate) fn claim(self: &Arc<Self>, thread: &str, turn: &str) -> Option<Claim> {
        let mut held = self.held();
        if held.contains_key(thread) {
            return None;
        }
        held.insert(thread.to_string(), Running { turn: turn.to_string(), interrupted: false, detached: false });
        Some(Claim { in_flight: Arc::clone(self), thread: thread.to_string(), turn: turn.to_string(), ended: false })
    }

    /// Marks the thread's running turn as asked to stop, and names it; none when the thread runs no turn, or runs one other than `named`.
    pub(crate) fn interrupt(&self, thread: &str, named: Option<&str>) -> Option<String> {
        let mut held = self.held();
        let running = held.get_mut(thread).filter(|r| named.is_none_or(|n| n == r.turn))?;
        running.interrupted = true;
        Some(running.turn.clone())
    }

    /// Whether the thread's running turn was asked to stop.
    pub(crate) fn stopping(&self, thread: &str) -> bool {
        self.held().get(thread).is_some_and(|r| r.interrupted)
    }

    /// Names the thread's running turn that a steer goes on in: none when the thread runs no turn, runs one other than `named`, or the turn is being stopped.
    pub(crate) fn steer(&self, thread: &str, named: Option<&str>) -> Option<String> {
        let held = self.held();
        held.get(thread).filter(|r| !r.interrupted && named.is_none_or(|n| n == r.turn)).map(|r| r.turn.clone())
    }

    /// The turn the thread runs, as far as the group knows.
    pub(crate) fn running(&self, thread: &str) -> Option<String> {
        self.held().get(thread).map(|r| r.turn.clone())
    }

    /// Notes that the thread's CLI conversation was detached while its turn runs; whether there was a turn.
    pub(crate) fn detach(&self, thread: &str) -> bool {
        self.held().get_mut(thread).map(|r| r.detached = true).is_some()
    }

    /// Whether the conversation was detached while the thread's turn ran.
    pub(crate) fn detached(&self, thread: &str) -> bool {
        self.held().get(thread).is_some_and(|r| r.detached)
    }
}

/// What a turn's claim found when its session ended.
pub struct End {
    pub interrupted: bool,
}

/// A thread's right to run a turn, held until the turn's task ends (or the turn fails to start).
pub struct Claim {
    in_flight: Arc<InFlight>,
    thread: String,
    turn: String,
    ended: bool,
}

impl Claim {
    /// Ends the turn, and says whether it was asked to stop.
    pub(crate) fn finish(&mut self) -> End {
        let mut held = self.in_flight.held();
        self.ended = true;
        let gone = held.remove(&self.thread).filter(|r| r.turn == self.turn);
        End { interrupted: gone.as_ref().is_some_and(|r| r.interrupted) }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if !self.ended {
            let mut held = self.in_flight.held();
            if held.get(&self.thread).is_some_and(|r| r.turn == self.turn) {
                held.remove(&self.thread);
            }
        }
    }
}

/// Everything the task of one turn holds.
pub struct TurnTask {
    pub runner: Arc<TurnRunner>,
    pub channel: Arc<dyn ExecutorChannel>,
    pub claim: Claim,
    pub thread: String,
    pub turn: String,
    pub driver: Driver,
    pub workspace: String,
    pub checkpoint_alias_prefix: Option<String>,
    pub start_checkpoint: Option<Checkpointed>,
    pub provider_completion: Option<serde_json::Value>,
}

impl TurnTask {
    /// Records events of the turn; a log that cannot be written is logged, because nobody is waiting on this task to tell.
    pub(crate) fn record(&self, events: impl IntoIterator<Item = ThreadEvent>) {
        for event in events {
            if let Err(e) = self.runner.engine().record(&self.thread, Some(&self.turn), event) {
                tracing::warn!(event = "agent_threads.record_failed", thread = %self.thread, turn = %self.turn, error = %e.0);
            }
        }
    }

    fn record_lifecycle(&self, event: LifecycleEvent) {
        let event = serde_json::to_value(event).expect("lifecycle event serialises");
        if let Err(error) = self.runner.engine().record_value(&self.thread, Some(&self.turn), event) {
            tracing::warn!(event = "agent_threads.record_failed", thread = %self.thread, turn = %self.turn, error = %error.0);
        }
    }

    fn publish_checkpoint(&self, phase: CheckpointPhase, checkpoint: &Checkpointed, changes: Option<Vec<DiffFile>>) {
        self.record_lifecycle(LifecycleEvent::CheckpointCreated {
            phase,
            reference: checkpoint.alias.as_ref().unwrap_or(&checkpoint.name).clone(),
            commit: checkpoint.commit.clone(),
            changes: changes.map(|files| files.into_iter().map(|file| serde_json::to_value(file).expect("file change serialises")).collect()),
        });
    }

    /// Follows one CLI process's events into the log until it ends; false when the executor went away and the process was stopped for it.
    async fn pump(&mut self, events: &mut mpsc::Receiver<ExecEvent>, calls: &mut Calls, failed: &mut bool, session: &mut Option<String>) -> bool {
        let mut start_pending = self.start_checkpoint.as_ref();
        loop {
            tokio::select! {
                next = events.recv() => match next {
                    None | Some(ExecEvent::Done) => {
                        if let Some(start) = start_pending.take() {
                            self.publish_checkpoint(CheckpointPhase::Start, start, None);
                        }
                        return true;
                    }
                    Some(ExecEvent::Session(id)) => {
                        // kept the moment it is announced: a restart in the middle of the turn leaves the thread able to go on with it
                        *session = Some(id);
                        self.keep_session(session.as_deref());
                    }
                    Some(ExecEvent::ProviderCompletion(completion)) => self.provider_completion = Some(completion),
                    Some(ExecEvent::ProviderEvent { provider, thread_id, event }) => {
                        let item_completed = event["type"] == "item.completed";
                        self.record_lifecycle(LifecycleEvent::ProviderEvent { provider, thread_id, event });
                        if item_completed {
                            if let Some(start) = start_pending.take() {
                                self.publish_checkpoint(CheckpointPhase::Start, start, None);
                            }
                        }
                    }
                    // The CLI ran at the executor, so its process ending in error while the channel is gone is the executor going away, however the two news race
                    Some(ExecEvent::Error(_)) if self.channel.is_closed() => {
                        self.runner.stop_process(&self.thread);
                        self.record([ThreadEvent::Error { code: EXECUTOR_GONE.into(), message: RemoteError::ExecutorGone.message() }]);
                        *failed = true;
                        return false;
                    }
                    Some(event) => {
                        *failed |= matches!(event, ExecEvent::Error(_));
                        self.record(calls.events(event));
                    }
                },
                _ = self.channel.closed() => {
                    self.runner.stop_process(&self.thread);
                    self.record([ThreadEvent::Error { code: EXECUTOR_GONE.into(), message: RemoteError::ExecutorGone.message() }]);
                    *failed = true;
                    return false;
                }
            }
        }
    }

    /// Follows the session's events into the log until the turn ends, records `interrupted`, `failed` or `completed`, and lets the thread's queue run its next
    /// prompt.
    pub(crate) async fn follow(mut self, mut events: mpsc::Receiver<ExecEvent>) {
        let mut calls = Calls::default();
        let (mut failed, mut session) = (false, None);
        self.pump(&mut events, &mut calls, &mut failed, &mut session).await;
        self.keep_session(session.as_deref());
        if let Some(start) = self.start_checkpoint.as_ref().filter(|_| !self.channel.is_closed()) {
            let executors = self.runner.executors().as_ref();
            let end_name = format!("{}-end", self.turn);
            let alias = self.checkpoint_alias_prefix.as_ref().map(|prefix| format!("{prefix}-end"));
            if let Some(end) = checkpoint::take(executors, &self.channel, &self.workspace, &self.thread, &end_name, alias.as_deref()).await {
                let changes = checkpoint::changes(executors, &self.channel, &self.workspace, start, &end).await;
                self.publish_checkpoint(CheckpointPhase::End, &end, changes);
            }
        }
        self.finish(failed);
    }

    pub(crate) fn finish(mut self, failed: bool) {
        let end = self.claim.finish();
        let reason = if end.interrupted { FinishReason::Interrupted } else if failed { FinishReason::Failed } else { FinishReason::Completed };
        // The executor is let go before the finish is recorded: whoever sees the thread idle may start a turn that binds it again
        self.runner.executors().unbind(&self.thread);
        let provider_completion = self.provider_completion.take().filter(|completion| match reason {
            FinishReason::Completed => completion.get("error").is_none(),
            FinishReason::Failed => completion.get("error").is_some(),
            _ => false,
        });
        self.record([ThreadEvent::TurnFinished { reason, cause: None, provider_completion }]);
        self.runner.release_requests(&self.thread);
        self.runner.start_next_later(&self.thread);
    }

    /// The thread keeps the conversation its CLI announced, while the turn still runs so that a detach that follows the turn's end finds it. Not when a
    /// detach already ran during the turn: the conversation is the one the person let go of.
    fn keep_session(&self, session: Option<&str>) {
        let Some(id) = session.filter(|_| !self.runner.in_flight().detached(&self.thread)) else { return };
        if let Err(e) = self.runner.engine().set_session(&self.thread, self.driver.id(), &self.turn, id) {
            tracing::warn!(event = "agent_threads.session_not_kept", thread = %self.thread, error = %e.0);
        }
    }
}
