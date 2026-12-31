use super::live::LiveSessions;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// Asks the thread's running turn to stop, at every CLI.
pub struct InterruptTurn {
    pub thread: String,
}

impl Message for InterruptTurn {
    /// Whether there was one.
    type Output = bool;
    type Error = Infallible;
}

pub struct InterruptTurnHandler {
    live: LiveSessions,
}

impl InterruptTurnHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<InterruptTurn> for InterruptTurnHandler {
    fn handle(&mut self, InterruptTurn { thread }: InterruptTurn) -> Result<bool, Infallible> {
        Ok(self.live.all().into_iter().filter(|d| d.interrupt(&thread)).count() > 0)
    }
}
