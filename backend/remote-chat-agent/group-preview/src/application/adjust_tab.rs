use super::failure::Failure;
use super::previews::Previews;
use agent_api_preview::sessions::{AdjustParams, SessionResult};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Changes the colour scheme or the zoom of a tab, or asks the app to reload it or clear its data.
pub struct AdjustTab(pub AdjustParams);

impl Message for AdjustTab {
    type Output = SessionResult;
    type Error = Failure;
}

pub struct AdjustTabHandler {
    previews: Arc<Previews>,
}

impl AdjustTabHandler {
    pub fn new(previews: Arc<Previews>) -> Self {
        Self { previews }
    }
}

impl Handler<AdjustTab> for AdjustTabHandler {
    async fn handle(&self, AdjustTab(p): AdjustTab) -> Result<SessionResult, Failure> {
        self.previews.adjust(p).map(|session| SessionResult { session })
    }
}
