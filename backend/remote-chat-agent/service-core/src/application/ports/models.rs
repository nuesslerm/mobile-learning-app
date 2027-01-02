//! The model table as the one-shot runs use it: looked up from the subscriptions and a public catalogue, never written by hand.
use rca_ladder::ladder::LadderFile;
use rca_ladder::table::Row;
use serde::Serialize;
use std::sync::Arc;

/// How new an answer has to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    /// Whatever is known; the sources are asked only when nothing is.
    Known,
    /// Of today.
    Today,
    /// Asked for now.
    Now,
}

/// A source that did not answer; what it said last stands in for it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Miss {
    pub source: String,
    pub why: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Models {
    /// When the sources answered, in milliseconds since 1970.
    pub asked_at: i64,
    /// Every model a subscription offers, in the order a ladder tries them.
    pub rows: Vec<Row>,
    /// What a run is put to, by job type.
    pub ladder_file: LadderFile,
    pub misses: Vec<Miss>,
}

/// Blocks while the sources are asked.
pub trait ModelTables: Send + Sync {
    fn models(&self, freshness: Freshness) -> Arc<Models>;
}
