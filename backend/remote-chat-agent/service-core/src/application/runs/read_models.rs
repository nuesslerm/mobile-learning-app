use super::{off_thread, Runs};
use crate::application::ports::models::{Freshness, Models};
use std::sync::Arc;
use use_case::{Handler, Message};

/// The model table, no older than asked for.
pub struct ReadModels {
    pub freshness: Freshness,
}

impl Message for ReadModels {
    type Output = Arc<Models>;
    type Error = String;
}

pub struct ReadModelsHandler {
    runs: Arc<Runs>,
}

impl ReadModelsHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<ReadModels> for ReadModelsHandler {
    async fn handle(&self, ReadModels { freshness }: ReadModels) -> Result<Arc<Models>, String> {
        let runs = Arc::clone(&self.runs);
        off_thread(move || runs.models.models(freshness)).await
    }
}
