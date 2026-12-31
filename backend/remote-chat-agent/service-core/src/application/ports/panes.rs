//! What is kept of the panes across restarts.
use agent_api_service::panes::PaneState;
use serde::{Deserialize, Serialize};

/// What the service kept of one pane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaneRecord {
    pub thread: String,
    pub state: PaneState,
    pub state_started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleared_at_ms: Option<u64>,
}

/// Where the records are kept: the adapter keeps them across restarts.
pub trait PaneStore: Send + Sync {
    fn load(&self) -> Result<Vec<PaneRecord>, String>;
    /// Replaces what is kept with `all`, whole or not at all.
    fn save(&self, all: &[PaneRecord]) -> Result<(), String>;
}
