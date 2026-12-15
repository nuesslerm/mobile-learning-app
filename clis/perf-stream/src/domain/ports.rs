use super::sample::Sample;
use std::time::Duration;

/// Where samples are kept and how a live viewer waits for new ones.
pub trait SampleStore: Send + Sync {
    fn append(&self, samples: Vec<Sample>) -> Result<(), String>;
    fn all(&self) -> Vec<Sample>;
    /// The samples at or after `index`, waiting up to `timeout` for the first one when there are none yet.
    fn wait_from(&self, index: usize, timeout: Duration) -> Vec<Sample>;
    fn clear(&self);
}
