use super::live::LiveSessions;
use use_case::{Handler, Message};

/// Gives the thread's running turn another prompt, without ending anything.
pub struct SteerTurn {
    pub thread: String,
    pub prompt: String,
}

impl Message for SteerTurn {
    type Output = ();
    type Error = String;
}

pub struct SteerTurnHandler {
    live: LiveSessions,
}

impl SteerTurnHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<SteerTurn> for SteerTurnHandler {
    async fn handle(&self, SteerTurn { thread, prompt }: SteerTurn) -> Result<(), String> {
        let [claude, codex, opencode] = self.live.all();
        let driver = [claude, opencode].into_iter().find(|d| d.alive(&thread)).unwrap_or(codex);
        driver.steer(&thread, &prompt).await
    }
}
