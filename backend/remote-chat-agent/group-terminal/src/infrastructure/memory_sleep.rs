use crate::application::ports::SleepStore;
use agent_api_terminal::SleepingWorkspace;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Keeps the sleep for the life of the process.
#[derive(Default)]
pub struct MemorySleep(Mutex<Vec<SleepingWorkspace>>);

impl MemorySleep {
    fn kept(&self) -> MutexGuard<'_, Vec<SleepingWorkspace>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SleepStore for MemorySleep {
    fn load(&self) -> Result<Vec<SleepingWorkspace>, String> {
        Ok(self.kept().clone())
    }

    fn save(&self, all: &[SleepingWorkspace]) -> Result<(), String> {
        *self.kept() = all.to_vec();
        Ok(())
    }
}
