//! The problem reader: captures of a problem become answers a model writes, each with its simpler and faster approaches, kept in one library that
//! the desktop reader and the phone's chat both read. `Problems` is what its use cases share: the library, its readers, the threads and the models.

pub mod archive_problem;
pub mod capture_problem;
pub mod continue_problem;
pub mod delete_problem;
pub mod follow_library;
pub mod generate_answer;
pub mod interpret_screenshot;
pub mod list_chats;
pub mod models;
pub mod optimize_answer;
pub mod read_chat;
pub mod read_destination;
pub mod read_library;
pub mod read_source;
pub mod retry_answer;
pub mod select_answer;
pub mod solve_alternate;
mod accept;
mod schedule;
mod sources;
pub(crate) mod steering;
mod threads;

use crate::domain::library::Library;
use agent_api_proto::Event;
use models::Models;
use rca_group_agent::ThreadEngine;
use rca_group_state::StateStore;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use steering::Steering;
use tokio::sync::broadcast;

pub const LIVE_DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

pub struct Problems {
    pub(crate) engine: Arc<dyn ThreadEngine>,
    store: Arc<dyn StateStore>,
    library: Mutex<Library>,
    events: broadcast::Sender<Arc<Event>>,
    models: Models,
    steering: Steering,
    workspace: String,
}

impl Problems {
    pub fn new(
        engine: Arc<dyn ThreadEngine>,
        store: Arc<dyn StateStore>,
        models: Models,
        workspace: String,
    ) -> Result<Arc<Self>, String> {
        let mut library: Library = store
            .get("reader", "library")
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        for answer in &mut library.answers {
            if answer.status == "working" {
                answer.status = if answer.base_complete {
                    "complete"
                } else {
                    "interrupted"
                }
                .into();
            }
        }
        Ok(Arc::new(Self {
            engine,
            store,
            models,
            workspace,
            library: Mutex::new(library),
            steering: Steering::default(),
            events: broadcast::channel(512).0,
        }))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Library> {
        self.library.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Every change of the library from now on.
    pub(crate) fn changes(&self) -> broadcast::Receiver<Arc<Event>> {
        self.events.subscribe()
    }

    /// The library as its readers are given it.
    pub(crate) fn snapshot(&self) -> Value {
        let library = self.lock();
        json!({"seq":library.seq,"selected":library.selected,"answers":library.answers})
    }

    fn notify(&self, library: &mut Library, kind: &str, data: Value) {
        library.seq += 1;
        let _ = self.events.send(Arc::new(Event {
            seq: library.seq,
            thread: None,
            turn: None,
            kind: kind.into(),
            data: data.as_object().cloned().unwrap_or_default(),
        }));
    }

    /// Keeps the library and tells its readers what the answer at `index` is now.
    fn publish(&self, library: &mut Library, index: usize) {
        let answer = library.answers[index].clone();
        if let Err(error) = self.save(library) {
            tracing::error!(event="reader.persist_failed",%error);
        }
        self.notify(library, "problem.answer", json!({"answer":answer}));
    }

    fn save(&self, library: &Library) -> Result<(), String> {
        self.store.set(
            "reader",
            "library",
            serde_json::to_value(library).map_err(|e| e.to_string())?,
        )
    }
}
