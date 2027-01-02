use super::ports::SessionDriver;
use crate::domain::Driver;
use std::sync::Arc;

/// The live sessions of each CLI: a turn goes to those of its driver, and a call that names only a thread to those that have the thread.
#[derive(Clone)]
pub struct LiveSessions {
    pub claude: Arc<dyn SessionDriver>,
    pub codex: Arc<dyn SessionDriver>,
    pub opencode: Arc<dyn SessionDriver>,
}

impl LiveSessions {
    pub(crate) fn of(&self, driver: &str) -> Result<&dyn SessionDriver, String> {
        match Driver::parse(driver) {
            Some(Driver::ClaudeAgent) => Ok(self.claude.as_ref()),
            Some(Driver::Codex) => Ok(self.codex.as_ref()),
            Some(Driver::Opencode) => Ok(self.opencode.as_ref()),
            None => Err(format!("{driver} has no live session")),
        }
    }

    pub(crate) fn all(&self) -> [&dyn SessionDriver; 3] {
        [self.claude.as_ref(), self.codex.as_ref(), self.opencode.as_ref()]
    }
}
