use serde_json::{json, Value};
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// One capture of an answer: its screenshot, or its accessibility text when it repeats an earlier press.
pub struct ReadSource {
    pub id: String,
    pub source: String,
}

impl Message for ReadSource {
    type Output = Value;
    type Error = String;
}

pub struct ReadSourceHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> ReadSourceHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<ReadSource> for ReadSourceHandler<'_> {
    fn handle(&mut self, ReadSource { id, source }: ReadSource) -> Result<Value, String> {
        let library = self.problems.lock();
        let target = library.answer(&id)?;
        match library.repeats.iter().find(|r| r.answer == id && r.source.id == source) {
            Some(repeat) if repeat.source.kind == "ax" => return Ok(json!(repeat.source)),
            None if !target.sources.iter().any(|s| s.id == source) => return Err("unknown source".into()),
            _ => {}
        }
        self.problems.store.get(&target.problem, &source).ok_or_else(|| "missing source".into())
    }
}
