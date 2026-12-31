use std::convert::Infallible;
use std::sync::Arc;
use super::{default_run_log, read_text, Runs};
use use_case::blocking::{Handler, Message};

/// The run log as text, its newest `limit` rows when asked, for the caller's `--stats` and `--savings`.
pub struct ReadRunLog {
    pub limit: Option<usize>,
}

impl Message for ReadRunLog {
    type Output = String;
    type Error = Infallible;
}

pub struct ReadRunLogHandler {
    runs: Arc<Runs>,
}

impl ReadRunLogHandler {
    pub fn new(runs: Arc<Runs>) -> Self {
        Self { runs }
    }
}

impl Handler<ReadRunLog> for ReadRunLogHandler {
    fn handle(&mut self, ReadRunLog { limit }: ReadRunLog) -> Result<String, Infallible> {
        let text = read_text(self.runs.files.as_ref(), &default_run_log(&self.runs.settings())).unwrap_or_default();
        Ok(match limit {
            Some(n) => {
                let lines: Vec<&str> = text.lines().collect();
                lines[lines.len().saturating_sub(n)..].join("\n")
            }
            None => text,
        })
    }
}
