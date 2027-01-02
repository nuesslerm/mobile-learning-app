use super::failure::Failure;
use super::previews::Previews;
use agent_api_preview::sessions::{CloseParams, CloseResult, ListParams, Runtime};
use rca_agent_core::BrowserPages;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Closes the tab named, or every tab of the thread, and the browser page of each that has one.
pub struct CloseTabs(pub CloseParams);

impl Message for CloseTabs {
    type Output = CloseResult;
    type Error = Failure;
}

pub struct CloseTabsHandler {
    previews: Arc<Previews>,
    browser: Option<Arc<dyn BrowserPages>>,
}

impl CloseTabsHandler {
    pub fn new(previews: Arc<Previews>, browser: Option<Arc<dyn BrowserPages>>) -> Self {
        Self { previews, browser }
    }
}

impl Handler<CloseTabs> for CloseTabsHandler {
    async fn handle(&self, CloseTabs(p): CloseTabs) -> Result<CloseResult, Failure> {
        let open = self.previews.list(ListParams { thread: p.thread.clone() }).sessions;
        let mut closed = Vec::new();
        for tab in open.into_iter().filter(|s| p.tab.as_ref().is_none_or(|id| *id == s.tab)) {
            if let (Some(browser), Some(workspace), Some(Runtime::Server)) = (&self.browser, &tab.workspace, tab.runtime) {
                browser.close_page(workspace, &tab.tab).await?;
            }
            closed.extend(self.previews.close(CloseParams { thread: p.thread.clone(), tab: Some(tab.tab) }).closed);
        }
        Ok(CloseResult { closed })
    }
}
