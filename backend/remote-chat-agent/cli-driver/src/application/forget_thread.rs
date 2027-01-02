use super::live::LiveSessions;
use std::convert::Infallible;
use use_case::blocking::{Handler, Message};

/// Lets the thread's conversation go: its next turn starts a new one.
pub struct ForgetThread {
    pub thread: String,
}

impl Message for ForgetThread {
    type Output = ();
    type Error = Infallible;
}

pub struct ForgetThreadHandler {
    live: LiveSessions,
}

impl ForgetThreadHandler {
    pub fn new(live: LiveSessions) -> Self {
        Self { live }
    }
}

impl Handler<ForgetThread> for ForgetThreadHandler {
    fn handle(&mut self, ForgetThread { thread }: ForgetThread) -> Result<(), Infallible> {
        for driver in self.live.all() {
            driver.forget(&thread);
        }
        Ok(())
    }
}
