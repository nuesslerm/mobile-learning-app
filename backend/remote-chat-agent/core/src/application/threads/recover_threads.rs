use crate::domain::decider::materialize_internal;
use crate::domain::projector::{project, ReadModel};
use crate::domain::types::{Activity, Body, Command, Session};
use serde_json::json;
use std::sync::Arc;
use super::{set_summary, Threads};
use use_case::blocking::{Handler, Message};

/// A turn found running at start and interrupted, with the agent session it ran in.
pub struct StaleTurn {
    pub thread_id: String,
    pub provider_session_id: Option<String>,
}

/// Lists the threads on disk (the index first, then every log the index does not know, which is every one in practice: the TypeScript engine
/// never wrote the index), and interrupts the ones a crash left with a running turn.
pub struct RecoverThreads;

impl Message for RecoverThreads {
    /// The turns it interrupted, so the caller can tell the agent that still runs them.
    type Output = Vec<StaleTurn>;
    type Error = String;
}

pub struct RecoverThreadsHandler {
    threads: Arc<Threads>,
}

impl RecoverThreadsHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }

    fn mark_interrupted(&self, thread_id: &str) -> Result<Option<StaleTurn>, String> {
        let mut st = self.threads.lock();
        self.threads.hydrate(&mut st, thread_id)?;
        let Some(thread) = st.model.threads.get(thread_id) else { return Ok(None) };
        let Some(turn) = thread.latest_turn.as_ref().filter(|t| t.state == "running") else { return Ok(None) };
        let stale = StaleTurn { thread_id: thread_id.to_string(), provider_session_id: thread.session.as_ref().and_then(|s| s.provider_session_id.clone()) };
        let turn_id = turn.turn_id.clone();
        let session = Session {
            cli: thread.session.as_ref().map_or_else(|| "opencode".to_string(), |s| s.cli.clone()),
            provider_session_id: thread.session.as_ref().and_then(|s| s.provider_session_id.clone()),
            status: "interrupted".into(),
            active_turn_id: Some(turn_id.clone()),
            last_error: None,
        };
        let (now, id) = (|| self.threads.clock.now_iso(), || self.threads.ids.uuid());
        let ctx = self.threads.context(&now, &id, "system", &[]);
        let set = Command { command_id: format!("system:restart:{}", self.threads.ids.uuid()), thread_id: thread_id.to_string(), body: Body::SessionSet { session } };
        let events = materialize_internal(&st.model, &set, &ctx);
        self.threads.commit(&mut st, &set.command_id, thread_id, events)?;
        let activity = Activity {
            id: self.threads.ids.uuid(),
            tone: "info".into(),
            kind: "turn.interrupted-on-restart".into(),
            summary: "Turn interrupted on restart".into(),
            payload: json!({ "turnId": turn_id, "reason": "engine restarted" }),
            turn_id: Some(turn_id),
            sequence: None,
            created_at: self.threads.clock.now_iso(),
        };
        let append = Command { command_id: format!("system:restart-activity:{}", self.threads.ids.uuid()), thread_id: thread_id.to_string(), body: Body::ActivityAppend { activity } };
        let events = materialize_internal(&st.model, &append, &ctx);
        self.threads.commit(&mut st, &append.command_id, thread_id, events)?;
        Ok(Some(stale))
    }
}

impl Handler<RecoverThreads> for RecoverThreadsHandler {
    fn handle(&mut self, _: RecoverThreads) -> Result<Vec<StaleTurn>, String> {
        let mut known = self.threads.store.list_summaries()?;
        for id in self.threads.store.list_thread_ids()? {
            if known.iter().any(|s| s.id == id) {
                continue;
            }
            let mut scratch = ReadModel::empty(&self.threads.clock.now_iso());
            let base = scratch.snapshot_sequence;
            let events = match self.threads.store.read_events(&id, None) {
                Ok(events) => events,
                Err(e) => {
                    tracing::warn!(thread_id = %id, error = %e, "engine.start.thread_skipped");
                    continue;
                }
            };
            for event in events {
                project(&mut scratch, &event);
                scratch.snapshot_sequence = base.max(event.sequence);
            }
            if let Some(thread) = scratch.threads.get(&id) {
                known.push(thread.summary());
            }
        }
        {
            let mut st = self.threads.lock();
            for summary in &known {
                set_summary(&mut st.summaries, summary.clone());
            }
        }
        let mut stale = Vec::new();
        for summary in &known {
            if summary.latest_turn.as_ref().is_some_and(|t| t.state == "running") {
                match self.mark_interrupted(&summary.id) {
                    Ok(turn) => stale.extend(turn),
                    Err(e) => tracing::warn!(thread_id = %summary.id, error = %e, "engine.start.thread_skipped"),
                }
            }
        }
        Ok(stale)
    }
}
