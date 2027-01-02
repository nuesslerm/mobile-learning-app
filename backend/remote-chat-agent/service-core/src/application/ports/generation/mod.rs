//! A model that writes an answer: what it is asked, and the session a correction steers instead of starting over.
use crate::domain::problem::Source;
use async_trait::async_trait;
use std::sync::Arc;
use tokio::sync::{mpsc, OnceCell};

pub mod measurement;
use measurement::Attempt;

#[derive(Clone)]
pub struct Task {
    pub attempt: Attempt,
    pub prompt: String,
    pub design: bool,
    pub question: Option<String>,
    pub sources: Vec<Source>,
    pub steering: Option<Binding>,
}

/// A session of the provider, which it lets go of when the last holder drops it.
pub trait HeldSession: Send + Sync {
    fn id(&self) -> &str;
}

/// The session a task shares with the one it corrects, and the message it is in it.
#[derive(Clone)]
pub struct Binding {
    pub session: Arc<OnceCell<Arc<dyn HeldSession>>>,
    pub message: String,
}

#[async_trait]
pub trait Generation: Send + Sync {
    #[cfg(feature = "testing")]
    fn experiment(&self) -> bool { false }

    async fn generate(
        &self,
        task: Task,
        model: &str,
        output: mpsc::Sender<String>,
    ) -> Result<(), String>;
}
