use std::sync::Arc;
use super::{neutral_view, NeutralView, Threads};
use use_case::blocking::{Handler, Message};

/// Every thread of the agent API that is not deleted, the one with the newest activity first (the later created first when two have the same
/// time). An archived thread is listed: the lifecycle says it is archived.
pub struct ListThreads;

impl Message for ListThreads {
    type Output = Vec<NeutralView>;
    type Error = String;
}

pub struct ListThreadsHandler {
    threads: Arc<Threads>,
}

impl ListThreadsHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<ListThreads> for ListThreadsHandler {
    fn handle(&mut self, _: ListThreads) -> Result<Vec<NeutralView>, String> {
        let mut st = self.threads.lock();
        self.threads.hydrate_all(&mut st)?;
        let ids: Vec<String> = st.summaries.iter().map(|s| s.id.clone()).collect();
        let mut views: Vec<NeutralView> = ids.iter().filter_map(|id| neutral_view(&st, id)).filter(|v| v.thread.deleted_at.is_none()).collect();
        views.reverse();
        views.sort_by(|a, b| b.thread.updated_at.cmp(&a.thread.updated_at));
        Ok(views)
    }
}
