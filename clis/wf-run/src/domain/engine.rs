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
    #[serde(default, rename = "startedMs")]
    pub started_ms: u64,
    #[serde(default, rename = "endedMs")]
    pub ended_ms: u64,
}

/// Reads what the targets print, as it comes.
pub type Reader = Box<dyn FnOnce(Box<dyn std::io::Read + Send>) + Send>;

/// What to run, and how.
#[derive(Default)]
pub struct Request<'a> {
    pub ids: &'a [String],
    /// Ignores the saved passes of these targets, not those of what they depend on.
    pub fresh: bool,
    pub env: Vec<(String, String)>,
    /// What runs is the commit being made: a staged file does not stop its passes from being saved for others.
    pub staged: bool,
    /// Without one, what the targets print goes to stderr.
    pub reader: Option<Reader>,
}

/// A build engine. Everything about which one it is stays in its adapter.
pub trait Engine {
    fn targets(&self) -> Result<Graph, String>;

    /// An unreachable store is an error: running everything instead would hide it.
    fn passed(&self, targets: &[&Target]) -> Result<Saved, String>;

    /// Runs the targets after what they depend on.
    fn run(&self, request: Request<'_>) -> Result<Vec<Outcome>, String>;
}
