//! The picture stream of a preview tab, as the socket that carries it calls it.
use crate::application::ports::AgentError;
use crate::application::preview::viewer;
use serde_json::Value;

pub struct Viewer(pub(crate) viewer::Viewer);

impl Viewer {
    pub fn frame(&mut self) -> Result<(Vec<u8>, Option<Value>), AgentError> {
        self.0.frame()
    }

    pub fn control(&self) -> Value {
        self.0.control()
    }

    pub fn viewport(&self) -> Value {
        self.0.viewport()
    }

    pub fn input(&mut self, message: &Value) -> Result<Option<Value>, AgentError> {
        self.0.input(message)
    }
}
