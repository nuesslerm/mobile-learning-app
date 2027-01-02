use super::failure::Failure;
use super::previews::Previews;
use agent_api_preview::sessions::{OpenParams, Runtime, SessionResult};
use agent_api_proto::code;
use rca_agent_core::BrowserPages;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Opens a preview tab of a thread. One that runs on the server opens a page of the host's browser first, and that page is closed again when
/// the tab cannot be kept.
pub struct OpenTab(pub OpenParams);

impl Message for OpenTab {
    type Output = SessionResult;
    type Error = Failure;
}

pub struct OpenTabHandler {
    previews: Arc<Previews>,
    browser: Option<Arc<dyn BrowserPages>>,
}

impl OpenTabHandler {
    pub fn new(previews: Arc<Previews>, browser: Option<Arc<dyn BrowserPages>>) -> Self {
        Self { previews, browser }
    }
}

impl Handler<OpenTab> for OpenTabHandler {
    async fn handle(&self, OpenTab(p): OpenTab) -> Result<SessionResult, Failure> {
        if p.runtime != Some(Runtime::Server) {
            return self.previews.open(p).map(|session| SessionResult { session });
        }
        let browser = self.browser.as_ref().ok_or_else(|| Failure::new("BROWSER_DISABLED", "This host cannot stream a browser"))?;
        let workspace = p.workspace.clone().filter(|w| !w.is_empty()).ok_or_else(|| Failure::new(code::INVALID_PARAMS, "A server preview needs a workspace"))?;
        let key = self.previews.next_tab_id();
        browser.open_page(&workspace, &key, p.url.as_deref()).await?;
        match self.previews.open_with_id(p, key.clone()) {
            Ok(session) => Ok(SessionResult { session }),
            Err(full) => {
                browser.close_page(&workspace, &key).await?;
                Err(full)
            }
        }
    }
}
