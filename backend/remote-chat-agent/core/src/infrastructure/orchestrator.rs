//! Engine events into backend calls:
//!
//!   turn-start-requested           start the turn at the thread's CLI
//!   turn-interrupt-requested       abort the session's turn
//!   approval-response-requested    answer the permission request
//!   user-input-response-requested  answer the question
//!   session-stop-requested         abort and forget the session
//!
//! Events of one thread are handled in order, by one worker that exists only while it has something to do; threads do not wait for
//! each other.

use crate::application::ports::Backend;
use crate::application::threads::recover_threads::StaleTurn;
use crate::application::turns::abort_stale_turn::{AbortStaleTurn, AbortStaleTurnHandler};
use crate::application::turns::answer_approval::{AnswerApproval, AnswerApprovalHandler};
use crate::application::turns::answer_question::{AnswerQuestion, AnswerQuestionHandler};
use crate::application::turns::interrupt_turn::{InterruptTurn, InterruptTurnHandler};
use crate::application::turns::start_turn::{StartTurn, StartTurnHandler};
use crate::application::turns::stop_session::{StopSession, StopSessionHandler};
use crate::application::turns::{Options, Turns};
use crate::domain::types::{Command, Event, Receipt};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use super::engine::Engine;
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use use_case::UseCase;

type Outcome = Result<(), String>;

/// How long a caller waits to hear whether the backend call of a command it dispatched worked.
const OUTCOME_WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Queue {
    events: VecDeque<Event>,
    running: bool,
}

pub struct Orchestrator {
    pub engine: Arc<Engine>,
    turns: Arc<Turns>,
    abort_stale: UseCase<AbortStaleTurn>,
    answer_approval: UseCase<AnswerApproval>,
    answer_question: UseCase<AnswerQuestion>,
    interrupt: UseCase<InterruptTurn>,
    start: UseCase<StartTurn>,
    stop: UseCase<StopSession>,
    queues: Mutex<HashMap<String, Queue>>,
    /// Callers waiting for the backend call of a command, by command id.
    outcomes: Mutex<HashMap<String, oneshot::Sender<Outcome>>>,
    me: Weak<Orchestrator>,
    runtime: Handle,
}

impl Orchestrator {
    pub fn new(engine: Arc<Engine>, backends: Vec<Arc<dyn Backend>>, options: Options) -> Arc<Self> {
        let turns = Arc::new(Turns::new(engine.threads(), backends, options));
        let orchestrator = Arc::new_cyclic(|me| Self {
            engine: Arc::clone(&engine),
            abort_stale: UseCase::bind(AbortStaleTurnHandler::new(turns.clone())),
            answer_approval: UseCase::bind(AnswerApprovalHandler::new(turns.clone())),
            answer_question: UseCase::bind(AnswerQuestionHandler::new(turns.clone())),
            interrupt: UseCase::bind(InterruptTurnHandler::new(turns.clone())),
            start: UseCase::bind(StartTurnHandler::new(turns.clone())),
            stop: UseCase::bind(StopSessionHandler::new(turns.clone())),
            turns,
            queues: Mutex::new(HashMap::new()),
            outcomes: Mutex::new(HashMap::new()),
            me: me.clone(),
            runtime: Handle::current(),
        });
        let weak = Arc::downgrade(&orchestrator);
        engine.threads().set_on_events(Arc::new(move |events: &[Event]| {
            if let Some(orchestrator) = weak.upgrade() {
                orchestrator.submit(events);
            }
        }));
        orchestrator
    }

    /// Files a picture to be sent with the turn that starts with this message; it must be filed before the turn is dispatched.
    pub fn attach_files(&self, message_id: &str, files: Vec<Value>) {
        self.turns.attach_files(message_id, files);
    }

    /// Takes back files filed for a turn that was never dispatched.
    pub fn discard_files(&self, message_id: &str) {
        self.turns.take_files(message_id);
    }

    /// Dispatches a command and, when the engine accepts it, waits (briefly) for the backend call it leads to: Err when that call
    /// failed. A command the engine rejects, or a call that is still running after the wait, is the receipt as it is.
    pub async fn dispatch_awaiting(&self, command: Command, actor: &str) -> Result<Receipt, String> {
        let command_id = command.command_id.clone();
        let (tx, rx) = oneshot::channel();
        self.outcomes.lock().unwrap_or_else(|e| e.into_inner()).insert(command_id.clone(), tx);
        let receipt = self.engine.dispatch(command, actor);
        if !receipt.as_ref().is_ok_and(|r| r.accepted) {
            self.outcomes.lock().unwrap_or_else(|e| e.into_inner()).remove(&command_id);
            return receipt;
        }
        match tokio::time::timeout(OUTCOME_WAIT, rx).await {
            Ok(Ok(Err(e))) => Err(e),
            _ => {
                self.outcomes.lock().unwrap_or_else(|e| e.into_inner()).remove(&command_id);
                receipt
            }
        }
    }

    /// After a restart: aborts each interrupted turn at the agent that still runs it. Best effort.
    pub fn recover(&self, stale: Vec<StaleTurn>) {
        for StaleTurn { thread_id, .. } in stale {
            let Some(me) = self.me.upgrade() else { return };
            self.runtime.spawn(async move {
                if let Err(e) = me.abort_stale.run(AbortStaleTurn { thread: thread_id.clone() }).await {
                    tracing::warn!(thread_id = %thread_id, error = %e, "reactor.recover.abort_failed");
                }
            });
        }
    }

    pub fn backend(&self, cli: &str) -> Option<&Arc<dyn Backend>> {
        self.turns.backends.get(cli)
    }

    pub fn clis(&self) -> Vec<String> {
        let mut clis: Vec<String> = self.turns.backends.keys().cloned().collect();
        clis.sort();
        clis
    }

    fn submit(&self, events: &[Event]) {
        for event in events {
            if !matches!(
                event.kind.as_str(),
                "thread.turn-start-requested" | "thread.turn-interrupt-requested" | "thread.approval-response-requested" | "thread.user-input-response-requested" | "thread.session-stop-requested"
            ) {
                continue;
            }
            let start = {
                let mut queues = self.queues.lock().unwrap_or_else(|e| e.into_inner());
                let queue = queues.entry(event.thread_id.clone()).or_default();
                queue.events.push_back(event.clone());
                !std::mem::replace(&mut queue.running, true)
            };
            if start {
                let Some(me) = self.me.upgrade() else { continue };
                let thread_id = event.thread_id.clone();
                self.runtime.spawn(async move { me.work(&thread_id).await });
            }
        }
    }

    async fn work(&self, thread_id: &str) {
        loop {
            let next = {
                let mut queues = self.queues.lock().unwrap_or_else(|e| e.into_inner());
                let queue = queues.entry(thread_id.to_string()).or_default();
                let next = queue.events.pop_front();
                if next.is_none() {
                    queues.remove(thread_id);
                }
                next
            };
            let Some(event) = next else { return };
            self.act(&event).await;
        }
    }

    async fn act(&self, event: &Event) {
        let thread = event.thread_id.clone();
        let text = |name: &str| event.payload.get(name).and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let result = match event.kind.as_str() {
            "thread.turn-start-requested" => self.start.run(StartTurn { thread, message: text("messageId") }).await,
            "thread.turn-interrupt-requested" => self.interrupt.run(InterruptTurn { thread }).await,
            "thread.approval-response-requested" => self.answer_approval.run(AnswerApproval { thread, request: text("requestId"), decision: text("decision") }).await,
            "thread.user-input-response-requested" => {
                let answers = event.payload.get("answers").and_then(|v| v.as_object()).cloned().unwrap_or_default();
                self.answer_question.run(AnswerQuestion { thread, request: text("requestId"), answers }).await
            }
            "thread.session-stop-requested" => self.stop.run(StopSession { thread }).await,
            _ => Ok(()),
        };
        if let Err(e) = &result {
            tracing::warn!(event_type = %event.kind, thread_id = %event.thread_id, error = %e, "reactor.handle.failed");
            if event.kind != "thread.turn-start-requested" {
                self.turns.record_failure(event, e);
            }
        }
        let waiting = event.command_id.as_ref().and_then(|id| self.outcomes.lock().unwrap_or_else(|e| e.into_inner()).remove(id));
        if let Some(waiting) = waiting {
            let _ = waiting.send(result);
        }
    }
}
