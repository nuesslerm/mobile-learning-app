//! What the group stands on besides the executors.
use agent_api_terminal::SleepingWorkspace;

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}

/// Where the sleeping workspaces are kept: the adapter keeps them across restarts.
pub trait SleepStore: Send + Sync {
    fn load(&self) -> Result<Vec<SleepingWorkspace>, String>;
    /// Replaces what is kept with `all`, whole or not at all.
    fn save(&self, all: &[SleepingWorkspace]) -> Result<(), String>;
}
