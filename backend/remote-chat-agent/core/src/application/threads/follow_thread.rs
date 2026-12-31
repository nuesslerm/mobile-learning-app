use crate::domain::types::ThreadItem;
use std::sync::Arc;
use super::Threads;
use tokio::sync::mpsc::UnboundedSender;
use use_case::blocking::{Handler, Message};

/// The channel gets the snapshot (or the events after `after`), then `Synchronized`, then every later event. Dropping the receiver
/// unsubscribes.
pub struct FollowThread {
    pub thread: String,
    pub after: Option<i64>,
    pub items: UnboundedSender<ThreadItem>,
}

impl Message for FollowThread {
    type Output = ();
    type Error = String;
}

pub struct FollowThreadHandler {
    threads: Arc<Threads>,
}

impl FollowThreadHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<FollowThread> for FollowThreadHandler {
    fn handle(&mut self, FollowThread { thread, after, items }: FollowThread) -> Result<(), String> {
        let mut st = self.threads.lock();
        match after {
            None => {
                self.threads.hydrate(&mut st, &thread)?;
                if let Some(known) = st.model.threads.get(&thread) {
                    let _ = items.send(ThreadItem::Snapshot(Box::new(known.clone())));
                }
            }
            Some(after) => {
                for event in self.threads.store.read_events(&thread, Some(after))? {
                    let _ = items.send(ThreadItem::Event(event));
                }
            }
        }
        let _ = items.send(ThreadItem::Synchronized);
        st.thread_listeners.entry(thread).or_default().push(items);
        Ok(())
    }
}
