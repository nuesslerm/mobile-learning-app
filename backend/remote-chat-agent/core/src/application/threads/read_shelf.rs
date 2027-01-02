use crate::domain::queries::{self, Cursor, Shelf, ShelfPage};
use std::sync::Arc;
use super::{neutral_view, NeutralView, Threads};
use use_case::blocking::{Handler, Message};

/// A page of the archived or the settled threads (`domain::queries::shelf`).
pub struct ReadShelf {
    pub which: Shelf,
    pub before: Option<Cursor>,
    pub limit: usize,
}

impl Message for ReadShelf {
    /// The page, and the views of the threads on it in its order.
    type Output = (ShelfPage, Vec<NeutralView>);
    type Error = String;
}

pub struct ReadShelfHandler {
    threads: Arc<Threads>,
}

impl ReadShelfHandler {
    pub fn new(threads: Arc<Threads>) -> Self {
        Self { threads }
    }
}

impl Handler<ReadShelf> for ReadShelfHandler {
    fn handle(&mut self, ReadShelf { which, before, limit }: ReadShelf) -> Result<(ShelfPage, Vec<NeutralView>), String> {
        let mut st = self.threads.lock();
        self.threads.hydrate_all(&mut st)?;
        let page = queries::shelf(&st.model, which, before.as_ref(), limit);
        let views = page.rows.iter().filter_map(|row| neutral_view(&st, &row.thread)).collect();
        Ok((page, views))
    }
}
