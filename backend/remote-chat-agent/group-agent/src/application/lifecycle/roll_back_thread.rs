use agent_api_agent::Status;
use agent_api_agent::lifecycle::{code, message, CodexRollback, RollbackParams, RollbackResult, ThreadState};
use crate::application::checkpoint::{live_turns, restore};
use crate::application::ports::engine::Command;
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use rca_cli_driver::application::roll_back_turns::RollBackTurns;
use serde_json::Value;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Takes the later turns out of the thread, and (unless asked not to) puts the workspace's files back to what the first of them started from.
/// The files go first and only for a rollback the engine would accept; a first dropped turn with no checkpoint refuses the whole rollback.
pub struct RollBackThread(pub RollbackParams);

impl Message for RollBackThread {
    type Output = RollbackResult;
    type Error = Refusal;
}

pub struct RollBackThreadHandler {
    runner: Arc<TurnRunner>,
}

impl RollBackThreadHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }

    /// Takes the later turns out of the Codex conversation too, when it is the thread's own and nothing has moved since the caller looked.
    async fn roll_back_codex(&self, p: &RollbackParams, codex: &CodexRollback, state: &ThreadState) -> Result<(), Refusal> {
        if state.thread.status != Status::Idle || state.archived_at_ms.is_some() || state.deleted_at_ms.is_some() {
            return Err(Refusal::invalid("Codex rollback requires an idle active thread"));
        }
        if self.runner.engine().provider_session(&p.thread, "codex")?.as_deref() != Some(&codex.session) {
            return Err(Refusal::invalid("the Codex conversation does not belong to this RCA thread"));
        }
        let events = self.runner.engine().history(&p.thread, 0, usize::MAX, false)?.map(|page| page.events).unwrap_or_default();
        let turns = live_turns(&events);
        let kept = turns.iter().position(|turn| *turn == p.turn)
            .ok_or_else(|| Refusal::invalid("Codex rollback target is not in RCA history"))?;
        if turns.last().map(String::as_str) != Some(&codex.expected_tip) || kept + 1 == turns.len() {
            return Err(Refusal::invalid("RCA history changed before the Codex rollback"));
        }
        let workspace = state.thread.workspace.as_deref().ok_or_else(|| Refusal::invalid("no workspace for Codex rollback"))?;
        let executors = self.runner.executors();
        let channel = executors.get(workspace).ok_or_else(|| Refusal::invalid("no executor for Codex rollback"))?;
        let place = executors.place(workspace);
        let cwd = place.prefix.as_deref().unwrap_or(".").into();
        let linker = self.runner.launcher().linker(&channel);
        self.runner.sessions().roll_back(RollBackTurns { workspace: workspace.into(), linker, cwd, thread: p.thread.clone(), session: codex.session.clone(), count: turns.len() - kept - 1 })
            .await.map_err(Refusal::invalid)
    }

    /// Whether there were files to put back.
    async fn restore_files(&self, p: &RollbackParams, state: &ThreadState) -> Result<bool, Refusal> {
        if p.restores_files() && state.thread.status != Status::Running {
            let events = self.runner.engine().history(&p.thread, 0, usize::MAX, false)?.map(|page| page.events).unwrap_or_default();
            let live = live_turns(&events);
            let first_dropped = live.iter().position(|t| *t == p.turn).and_then(|at| live.get(at + 1));
            if let Some(first) = first_dropped {
                let workspace = state.thread.workspace.clone().ok_or_else(|| Refusal::new(code::NO_CHECKPOINT, message::no_checkpoint(&p.thread, first)))?;
                restore(self.runner.executors().as_ref(), &workspace, &p.thread, first).await?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Handler<RollBackThread> for RollBackThreadHandler {
    async fn handle(&self, RollBackThread(p): RollBackThread) -> Result<RollbackResult, Refusal> {
        let claim = if p.codex.is_some() {
            Some(self.runner.in_flight().claim(&p.thread, "rollback")
                .ok_or_else(|| Refusal::invalid("the thread is busy"))?)
        } else {
            None
        };
        let state = self.runner.state(&p.thread)?;
        if let Some(codex) = &p.codex {
            self.roll_back_codex(&p, codex, &state).await?;
        }
        let restored = self.restore_files(&p, &state).await?;
        let events = self.runner.decide(&p.thread, Command::Rollback { turn: p.turn.clone(), restore_files: restored })?;
        drop(claim);
        let dropped = events.first().and_then(|e| e.data.get("dropped")).and_then(Value::as_array).map(|all| all.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
        Ok(RollbackResult { seq: self.runner.seq_of(&p.thread, &events)?, thread: p.thread, turn: p.turn, dropped, restored_files: restored })
    }
}
