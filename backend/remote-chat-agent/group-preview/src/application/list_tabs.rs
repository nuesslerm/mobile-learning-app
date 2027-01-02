use super::previews::Previews;
use agent_api_preview::sessions::{ListParams, ListResult};
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

/// The tabs of a thread, the one changed longest ago first.
pub struct ListTabs(pub ListParams);

impl Message for ListTabs {
    type Output = ListResult;
    type Error = Infallible;
}

pub struct ListTabsHandler {
    previews: Arc<Previews>,
}

impl ListTabsHandler {
    pub fn new(previews: Arc<Previews>) -> Self {
        Self { previews }
    }
}

impl Handler<ListTabs> for ListTabsHandler {
    async fn handle(&self, ListTabs(p): ListTabs) -> Result<ListResult, Infallible> {
        Ok(self.previews.list(p))
    }
}
