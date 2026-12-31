use super::failure::Failure;
use super::previews::Previews;
use agent_api_preview::sessions::{ResizeParams, SessionResult};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Gives a tab another viewport.
pub struct ResizeTab(pub ResizeParams);

impl Message for ResizeTab {
    type Output = SessionResult;
    type Error = Failure;
}

pub struct ResizeTabHandler {
    previews: Arc<Previews>,
}

impl ResizeTabHandler {
    pub fn new(previews: Arc<Previews>) -> Self {
        Self { previews }
    }
}

impl Handler<ResizeTab> for ResizeTabHandler {
    async fn handle(&self, ResizeTab(p): ResizeTab) -> Result<SessionResult, Failure> {
        self.previews.resize(p).map(|session| SessionResult { session })
    }
}
