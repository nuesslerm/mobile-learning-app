use crate::domain::run_rows;
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use super::record::Record;
use super::Runs;
use use_case::blocking::{Handler, Message};

/// The newest runs, newest first, filtered by `agent` and by `text` found in the prompt.
pub struct ListRuns {
    pub agent: Option<String>,
    pub text: Option<String>,
}

impl Message for ListRuns {
    type Output = Vec<Value>;
    type Error = Infallible;
}

pub struct ListRunsHandler {
    runs: Arc<Runs>,
}

impl ListRunsHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<ListRuns> for ListRunsHandler {
    fn handle(&mut self, ListRuns { agent, text }: ListRuns) -> Result<Vec<Value>, Infallible> {
        let rows = Record::new(self.runs.files.as_ref(), &self.runs.settings()).rows();
        Ok(run_rows::listed(rows, self.runs.now_ms(), agent.as_deref(), text.as_deref()))
    }
}
