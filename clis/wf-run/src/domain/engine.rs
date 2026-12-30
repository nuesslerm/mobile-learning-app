use super::{Graph, Target};
use serde::Deserialize;
use std::collections::BTreeSet;

/// The targets with an earlier pass of the same hash, by id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Known(BTreeSet<String>),
    /// The shared store is switched off, so nothing can be skipped. Says why.
    Off(String),
}

#[derive(Clone, Debug, Deserialize)]
pub struct Outcome {
    pub id: String,
    #[serde(default)]
    pub hash: String,
    /// `ran`, `replayed`, or `skipped` when something it needs failed.
    pub outcome: String,
    pub passed: bool,
    pub ms: u64,
}

/// A build engine. Everything about which one it is stays in its adapter.
pub trait Engine {
    fn targets(&self) -> Result<Graph, String>;

    /// An unreachable store is an error: running everything instead would hide it.
    fn passed(&self, targets: &[&Target]) -> Result<Saved, String>;

    /// Runs the targets after what they depend on. `fresh` ignores their saved passes, not those of what they depend on.
    fn run(&self, ids: &[String], fresh: bool) -> Result<Vec<Outcome>, String>;
}
