use agent_api_agent::lifecycle::{ShelfParams, ShelfResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// A page of the archived or the settled threads.
pub struct ReadShelf(pub ShelfParams);

impl Message for ReadShelf {
    type Output = ShelfResult;
    type Error = Refusal;
}

pub struct ReadShelfHandler {
    runner: Arc<TurnRunner>,
}

impl ReadShelfHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ReadShelf> for ReadShelfHandler {
    async fn handle(&self, ReadShelf(p): ReadShelf) -> Result<ShelfResult, Refusal> {
        Ok(self.runner.engine().shelf(p.shelf, p.before.clone(), p.page() as usize)?)
    }
}
