//! How often each sweep runs.
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub struct Intervals {
    pub containers: Duration,
    pub host: Duration,
    pub runner: Duration,
    pub storage: Duration,
    pub prune: Duration,
}

impl Default for Intervals {
    fn default() -> Self {
        Self {
            containers: Duration::from_secs(15),
            host: Duration::from_secs(15),
            runner: Duration::from_secs(15),
            storage: Duration::from_secs(15 * 60),
            prune: Duration::from_secs(6 * 3600),
        }
    }
}
