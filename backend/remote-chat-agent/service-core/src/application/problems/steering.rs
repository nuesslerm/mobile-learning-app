//! The provider sessions of the answers being written, so a correction can join the one it corrects.
use crate::application::ports::generation::{Binding, HeldSession};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use tokio::sync::OnceCell;

type Slot = OnceCell<Arc<dyn HeldSession>>;

#[derive(Default)]
pub(crate) struct Steering(Mutex<HashMap<String, Weak<Slot>>>);

impl Steering {
    pub(crate) fn bind(&self, id: &str, previous: Option<&str>, message: String) -> Binding {
        let mut active = self.0.lock().unwrap_or_else(|e| e.into_inner());
        active.retain(|_, session| session.strong_count() > 0);
        let session = previous
            .and_then(|id| active.get(id)?.upgrade())
            .unwrap_or_default();
        active.insert(id.to_owned(), Arc::downgrade(&session));
        Binding { session, message }
    }
}
