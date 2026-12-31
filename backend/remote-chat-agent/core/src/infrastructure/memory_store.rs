use crate::application::ports::store::Store;
use crate::domain::types::{Event, Summary, Thread};
use std::collections::HashMap;
use std::sync::Mutex;

/// The log of an engine that keeps nothing past its process.
#[derive(Default)]
pub struct MemoryStore {
    events: Mutex<HashMap<String, Vec<Event>>>,
    snapshots: Mutex<Vec<Thread>>,
}

impl Store for MemoryStore {
    fn append(&self, thread_id: &str, events: &[Event]) -> Result<(), String> {
        self.events.lock().unwrap_or_else(|e| e.into_inner()).entry(thread_id.to_string()).or_default().extend_from_slice(events);
        Ok(())
    }

    fn read_events(&self, thread_id: &str, after: Option<i64>) -> Result<Vec<Event>, String> {
        let all = self.events.lock().unwrap_or_else(|e| e.into_inner());
        Ok(all.get(thread_id).map(|v| v.iter().filter(|e| after.is_none_or(|a| e.sequence > a)).cloned().collect()).unwrap_or_default())
    }

    fn list_summaries(&self) -> Result<Vec<Summary>, String> {
        Ok(self.snapshots.lock().unwrap_or_else(|e| e.into_inner()).iter().map(Thread::summary).collect())
    }

    fn list_thread_ids(&self) -> Result<Vec<String>, String> {
        let mut ids: Vec<String> = self.events.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
        ids.sort();
        Ok(ids)
    }

    fn read_snapshot(&self, thread_id: &str) -> Result<Option<Thread>, String> {
        Ok(self.snapshots.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|t| t.id == thread_id).cloned())
    }
}
