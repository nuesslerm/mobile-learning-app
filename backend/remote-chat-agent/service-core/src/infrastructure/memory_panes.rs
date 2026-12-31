use crate::application::ports::panes::{PaneRecord, PaneStore};
use std::sync::Mutex;

/// The store a service has until it is given another: it keeps the records for the life of the process.
#[derive(Default)]
pub struct MemoryPanes(Mutex<Vec<PaneRecord>>);

impl PaneStore for MemoryPanes {
    fn load(&self) -> Result<Vec<PaneRecord>, String> {
        Ok(self.0.lock().unwrap_or_else(|p| p.into_inner()).clone())
    }

    fn save(&self, all: &[PaneRecord]) -> Result<(), String> {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = all.to_vec();
        Ok(())
    }
}
