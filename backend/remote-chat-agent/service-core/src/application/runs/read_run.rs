use crate::domain::run_rows;
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use super::record::Record;
use super::Runs;
use use_case::blocking::{Handler, Message};

/// One run with its lines, none for an unknown id; a run that has not ended has no line yet.
pub struct ReadRun {
    pub run: String,
}

impl Message for ReadRun {
    type Output = Option<Value>;
    type Error = Infallible;
}

pub struct ReadRunHandler {
    runs: Arc<Runs>,
}

impl ReadRunHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<ReadRun> for ReadRunHandler {
    fn handle(&mut self, ReadRun { run }: ReadRun) -> Result<Option<Value>, Infallible> {
        let rows = Record::new(self.runs.files.as_ref(), &self.runs.settings()).rows();
        Ok(run_rows::one(rows, self.runs.now_ms(), &run))
    }
}
