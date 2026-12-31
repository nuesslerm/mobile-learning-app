use crate::domain::types::{Command, Receipt};
use std::sync::Arc;
use super::Threads;
use use_case::blocking::{Handler, Message};

/// Decides a command against the thread's state and commits what it decides; a refused command is a receipt that says why.
pub struct DispatchCommand {
    pub command: Command,
    pub actor: String,
}

impl Message for DispatchCommand {
    type Output = Receipt;
    type Error = String;
}

pub struct DispatchCommandHandler {
    threads: Arc<Threads>,
}

impl DispatchCommandHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<DispatchCommand> for DispatchCommandHandler {
    fn handle(&mut self, DispatchCommand { command, actor }: DispatchCommand) -> Result<Receipt, String> {
        self.threads.dispatch(command, &actor)
    }
}
