//! A model turn run as a thread turn: the ladder's attempt on the thread backend (`turn.start` at an executor), so every CLI keeps its
//! own session handling. The slot is bound once the agent API exists, since the thread groups are built after the ports.

use async_trait::async_trait;
use std::sync::{Arc, OnceLock};

/// Token counts of a turn, as the engine reports them.
#[derive(Debug, Clone, PartialEq)]
pub struct Usage {
    pub input: Option<f64>,
    pub output: Option<f64>,
    pub reasoning: Option<f64>,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
}

#[derive(Debug)]
pub struct ThreadReply {
    pub text: String,
    /// The thread the turn ran on.
    pub thread: String,
    pub usage: Option<Usage>,
}

#[derive(Debug)]
pub struct ThreadFailure {
    /// The turn ran out of time, not out of luck.
    pub timeout: bool,
    pub message: String,
}

#[async_trait]
pub trait ThreadTurns: Send + Sync {
    /// Runs `prompt` on a new thread with `driver` (`opencode`, `claudeAgent`, `codex`) and `model`, and answers what the turn said.
    async fn turn(&self, driver: &str, model: Option<&str>, prompt: &str) -> Result<ThreadReply, ThreadFailure>;
}

#[derive(Default)]
pub struct ThreadSlot(OnceLock<Arc<dyn ThreadTurns>>);

impl ThreadSlot {
    pub fn bind(&self, turns: Arc<dyn ThreadTurns>) {
        let _ = self.0.set(turns);
    }

    pub fn get(&self) -> Option<&Arc<dyn ThreadTurns>> {
        self.0.get()
    }
}
