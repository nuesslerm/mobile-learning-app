use super::refusal::Refusal;
use super::sleeps::Sleeps;
use agent_api_terminal::SleepingResult;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The sleeping workspaces by name, or only the one asked for.
pub struct ListSleeping {
    pub only: Option<String>,
}

impl Message for ListSleeping {
    type Output = SleepingResult;
    type Error = Refusal;
}

pub struct ListSleepingHandler {
    sleeps: Arc<Sleeps>,
}

impl ListSleepingHandler {
    pub fn new(sleeps: Arc<Sleeps>) -> Self {
        Self { sleeps }
    }
}

impl Handler<ListSleeping> for ListSleepingHandler {
    async fn handle(&self, ListSleeping { only }: ListSleeping) -> Result<SleepingResult, Refusal> {
        let mut sleeping = self.sleeps.all()?;
        sleeping.retain(|s| only.as_ref().is_none_or(|w| *w == s.workspace));
        sleeping.sort_by(|a, b| a.workspace.cmp(&b.workspace));
        Ok(SleepingResult { sleeping })
    }
}
