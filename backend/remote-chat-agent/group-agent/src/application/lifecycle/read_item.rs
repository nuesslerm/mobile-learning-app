use agent_api_agent::lifecycle::{code, message, ItemGetParams, ItemGetResult};
use agent_api_agent::{TranscriptItem, TranscriptResult};
use crate::application::refusal::Refusal;
use crate::application::runner::TurnRunner;
use std::sync::Arc;
use use_case::{Handler, Message};

/// One row of the transcript, by the `seq` of the event that opened it.
pub struct ReadItem(pub ItemGetParams);

impl Message for ReadItem {
    type Output = ItemGetResult;
    type Error = Refusal;
}

pub struct ReadItemHandler {
    runner: Arc<TurnRunner>,
}

impl ReadItemHandler {
    pub fn new(runner: Arc<TurnRunner>) -> Self {
        Self { runner }
    }
}

impl Handler<ReadItem> for ReadItemHandler {
    async fn handle(&self, ReadItem(p): ReadItem) -> Result<ItemGetResult, Refusal> {
        let page = self.runner.engine().history(&p.thread, 0, usize::MAX, false)?.ok_or_else(|| Refusal::not_found(&p.thread))?;
        let item = TranscriptResult::fold(&p.thread, &page.events).items.into_iter().find(|item| seq_of_item(item) == p.seq);
        match item {
            Some(item) => Ok(ItemGetResult { thread: p.thread, item }),
            None => Err(Refusal::new(code::ITEM_NOT_FOUND, message::item_not_found(&p.thread, p.seq))),
        }
    }
}

/// The `seq` of the event a transcript row opened.
fn seq_of_item(item: &TranscriptItem) -> u64 {
    match item {
        TranscriptItem::Message { seq, .. } | TranscriptItem::Reasoning { seq, .. } | TranscriptItem::Tool { seq, .. } | TranscriptItem::File { seq, .. } | TranscriptItem::Plan { seq, .. } | TranscriptItem::Error { seq, .. } => *seq,
    }
}
