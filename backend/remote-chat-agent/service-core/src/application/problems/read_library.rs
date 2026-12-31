use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use super::Problems;
use use_case::blocking::{Handler, Message};

/// The library as its readers are given it.
pub struct ReadLibrary;

impl Message for ReadLibrary {
    type Output = Value;
    type Error = Infallible;
}

pub struct ReadLibraryHandler<'a> {
    problems: &'a Arc<Problems>,
}

impl<'a> ReadLibraryHandler<'a> {
    pub fn new(problems: &'a Arc<Problems>) -> Self {
        Self { problems }
    }
}

impl Handler<ReadLibrary> for ReadLibraryHandler<'_> {
    fn handle(&mut self, ReadLibrary: ReadLibrary) -> Result<Value, Infallible> {
        Ok(self.problems.snapshot())
    }
}
