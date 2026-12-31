use crate::domain::types::{Body, Command, Session};
use std::sync::Arc;
use super::Turns;
use super::ingestion::Wiring;
use super::super::ports::SendTurn;
use use_case::{Handler, Message};

/// Creates the session if the thread has none, opens the event stream, marks the turn running and sends the prompt. A turn that cannot be
/// started leaves an error session behind.
pub struct StartTurn {
    pub thread: String,
    pub message: String,
}

impl Message for StartTurn {
    type Output = ();
    type Error = String;
}

pub struct StartTurnHandler {
    turns: Arc<Turns>,
}

impl StartTurnHandler {
    pub fn new(turns: Arc<Turns>) -> Self {
        Self { turns }
    }
}

impl Handler<StartTurn> for StartTurnHandler {
    async fn handle(&self, StartTurn { thread, message }: StartTurn) -> Result<(), String> {
        // Taken first: a turn that cannot start must not leave its files behind.
        let files = self.turns.take_files(&message);
        let Some(thread) = self.turns.threads.with_thread(&thread, |t| t.cloned())? else { return Ok(()) };
        let cli = thread.model_selection.cli.clone();
        let Some(backend) = self.turns.backends.get(&cli) else {
            if let Some(backend) = self.turns.backends.values().next() {
                self.turns.fail_turn(&thread, backend, format!("this service has no {cli} backend"));
            }
            return Ok(());
        };
        self.turns.adopt(&thread, backend);
        if backend.session_for(&thread.id).is_none() {
            if let Err(e) = backend.start_session(&thread.id, &thread.runtime_mode).await {
                tracing::warn!(thread_id = %thread.id, cli = %cli, error = %e, "reactor.start_session.failed");
                self.turns.fail_turn(&thread, backend, e);
                return Ok(());
            }
        }
        let Some(asked) = thread.messages.iter().find(|m| m.id == message) else { return Ok(()) };

        let wiring = Arc::new(Wiring { threads: Arc::clone(&self.turns.threads), backend: Arc::clone(backend), options: self.turns.options });
        if let Err(e) = self.turns.ingestions.begin(&wiring, &thread.id, &thread.cwd).await {
            self.turns.fail_turn(&thread, backend, format!("cannot open the {cli} event stream: {e}"));
            return Ok(());
        }
        // Running before the prompt goes out: a turn that settles at once must not be overwritten by a late running.
        let running = Session {
            cli: cli.clone(),
            provider_session_id: backend.session_for(&thread.id),
            status: "running".into(),
            active_turn_id: Some(format!("turn_{}", self.turns.threads.ids.hex(5))),
            last_error: None,
        };
        let mark = Command { command_id: format!("provider:turn-running:{}", self.turns.threads.ids.uuid()), thread_id: thread.id.clone(), body: Body::SessionSet { session: running } };
        self.turns.threads.dispatch(mark, "provider")?;

        let send = SendTurn { thread_id: &thread.id, text: &asked.text, model: &thread.model_selection, runtime_mode: &thread.runtime_mode, interaction_mode: &thread.interaction_mode, files: &files };
        if let Err(e) = backend.send_turn(&send).await {
            self.turns.ingestions.cancel(&thread.id);
            self.turns.fail_turn(&thread, backend, e);
        }
        Ok(())
    }
}
