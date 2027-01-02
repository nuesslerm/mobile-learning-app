//! What the cache budget check publishes per provider.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CacheVerdict {
    pub provider: String,
    /// Whether the provider's billed month-to-date spend reached its hard stop.
    pub over: bool,
    pub observed_at: String,
    pub observed_at_s: i64,
}
