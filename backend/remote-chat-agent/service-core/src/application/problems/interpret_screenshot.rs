use crate::application::ports::generation::Task;
use crate::domain::problem::heading;
use std::sync::Arc;
use super::Problems;
use tokio::sync::watch;
use tokio::time::Instant;
use use_case::{Handler, Message};

/// Has a model read the task off a screenshot, for the approaches that start before the main answer names it.
pub struct InterpretScreenshot {
    pub(super) reader: Task,
    pub(super) start: Instant,
    pub(super) found: watch::Sender<Option<String>>,
}

impl Message for InterpretScreenshot {
    type Output = ();
    type Error = String;
}

pub struct InterpretScreenshotHandler {
    problems: Arc<Problems>,
}

impl InterpretScreenshotHandler {
    pub fn new(problems: Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<InterpretScreenshot> for InterpretScreenshotHandler {
    async fn handle(&self, InterpretScreenshot { reader, start, found }: InterpretScreenshot) -> Result<(), String> {
        let mut text = String::new();
        let keep = |said: &str| {
            text = said.to_owned();
            Ok(())
        };
        self.problems.models.race_optional(reader, start, keep).await?;
        if let Some(body) = heading(&text, "Answer").filter(|s| !s.is_empty()) {
            found.send_replace(Some(body));
        }
        Ok(())
    }
}
