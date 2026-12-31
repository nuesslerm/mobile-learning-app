use std::convert::Infallible;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// The answer the next capture is about.
pub struct ReadDestination;

impl Message for ReadDestination {
    type Output = Option<String>;
    type Error = Infallible;
}

pub struct ReadDestinationHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> ReadDestinationHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<ReadDestination> for ReadDestinationHandler<'_> {
    fn handle(&mut self, ReadDestination: ReadDestination) -> Result<Option<String>, Infallible> {
        Ok(self.problems.lock().selected.clone())
    }
}
