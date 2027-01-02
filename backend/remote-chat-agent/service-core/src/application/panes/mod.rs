//! The agents of the service as a person's list shows them. Each thread is a pane; the service learns what its turns do from the events the engine
//! records and keeps, per thread, the state and when it began, when its finish was last marked read, and when it was cleared. The thread's title,
//! workspace and whether it runs are the engine's, read when the list is.

pub mod list_panes;
pub mod mark_panes;
pub mod move_pane;

use rca_group_agent::{EngineError, ThreadEngine};
use std::sync::{Arc, Mutex, MutexGuard};
use super::ports::panes::{PaneRecord, PaneStore};
use super::ports::ActivityClock;

pub struct Board {
    clock: Arc<dyn ActivityClock>,
    store: Arc<dyn PaneStore>,
    engine: Arc<dyn ThreadEngine>,
    records: Mutex<Vec<PaneRecord>>,
}

/// A refusal of a use case: the code and message of the answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl From<EngineError> for Failure {
    fn from(e: EngineError) -> Self {
        Self { code: "INTERNAL".into(), message: e.0 }
    }
}

impl Board {
    /// The records come from `store`; one that cannot be read starts the service with none (and is logged), never refuses to start it.
    pub fn new(clock: Arc<dyn ActivityClock>, store: Arc<dyn PaneStore>, engine: Arc<dyn ThreadEngine>) -> Self {
        let records = store.load().unwrap_or_else(|why| {
            tracing::warn!(event = "panes.load_failed", reason = %why);
            Vec::new()
        });
        Self { clock, store, engine, records: Mutex::new(records) }
    }

    fn records(&self) -> MutexGuard<'_, Vec<PaneRecord>> {
        self.records.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save(&self, records: &[PaneRecord]) {
        if let Err(why) = self.store.save(records) {
            tracing::warn!(event = "panes.save_failed", reason = %why);
        }
    }
}
