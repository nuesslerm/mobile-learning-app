use crate::domain::problem::{Capture, Mode, Source};
use serde_json::Value;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// Asks a chat's next question of the answer its thread is at.
pub struct ContinueProblem {
    pub thread: String,
    /// The id the client gave its message, when it gave one.
    pub message: Option<String>,
    pub text: String,
}

impl Message for ContinueProblem {
    type Output = Value;
    type Error = String;
}

pub struct ContinueProblemHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> ContinueProblemHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<ContinueProblem> for ContinueProblemHandler<'_> {
    fn handle(&mut self, ContinueProblem { thread, message, text }: ContinueProblem) -> Result<Value, String> {
        let parent = self.problems.lock().tip(&thread).cloned().ok_or("unavailable destination")?;
        let id = message.unwrap_or_else(|| self.problems.engine.new_id());
        let at = parent.sources.last().map_or(1, |s| s.at.saturating_add(1));
        self.problems.capture(Capture {
            id: id.clone(),
            parent: Some(parent.id),
            mode: Mode::Continue,
            pseudo: false,
            steer: false,
            trial: Default::default(),
            sources: vec![Source { id, kind: "chat".into(), text, at, image: None, desktop: None }],
        })
    }
}
