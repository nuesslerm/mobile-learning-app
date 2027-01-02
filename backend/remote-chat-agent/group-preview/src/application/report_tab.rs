use super::failure::Failure;
use super::previews::Previews;
use agent_api_preview::sessions::{ReportParams, SessionResult};
use std::sync::Arc;
use use_case::{Handler, Message};

/// Records where the app says a tab navigated to.
pub struct ReportTab(pub ReportParams);

impl Message for ReportTab {
    type Output = SessionResult;
    type Error = Failure;
}

pub struct ReportTabHandler {
    previews: Arc<Previews>,
}

impl ReportTabHandler {
    pub fn new(previews: Arc<Previews>) -> Self {
        Self { previews }
    }
}

impl Handler<ReportTab> for ReportTabHandler {
    async fn handle(&self, ReportTab(p): ReportTab) -> Result<SessionResult, Failure> {
        self.previews.report(p).map(|session| SessionResult { session })
    }
}
