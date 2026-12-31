//! The sleeping workspaces, read and changed under one lock that is never held across a call to an executor.
use super::ports::SleepStore;
use super::refusal::{refuse, Refusal};
use super::terminal::lock;
use agent_api_terminal::{code, SleepingWorkspace};
use std::sync::{Arc, Mutex};

pub struct Sleeps {
    store: Arc<dyn SleepStore>,
    held: Mutex<()>,
}

fn unavailable(why: String) -> Refusal {
    refuse(code::SLEEP_UNAVAILABLE, why)
}

impl Sleeps {
    pub fn new(store: Arc<dyn SleepStore>) -> Sleeps {
        Sleeps { store, held: Mutex::new(()) }
    }

    pub(crate) fn all(&self) -> Result<Vec<SleepingWorkspace>, Refusal> {
        let _held = lock(&self.held);
        self.store.load().map_err(unavailable)
    }

    /// Keeps what `change` leaves when it says it changed something.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut Vec<SleepingWorkspace>) -> bool) -> Result<(), Refusal> {
        let _held = lock(&self.held);
        let mut all = self.store.load().map_err(unavailable)?;
        if change(&mut all) {
            self.store.save(&all).map_err(unavailable)?;
        }
        Ok(())
    }
}
