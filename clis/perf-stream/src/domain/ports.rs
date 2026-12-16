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

/// What the host sees of the process being measured, from outside the app (the app's own CPU and memory readings need a native module Expo Go lacks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostReading {
    pub cpu: Option<f64>,
    pub mem_mb: f64,
}

pub trait HostProbe: Send + Sync {
    fn read(&self) -> Option<HostReading>;
}

/// Where the JS thread spent its time during one profiling window, by function; the window began at `from_ms` (Unix epoch) and ends when it is drained.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionWindow {
    pub from_ms: u64,
    pub top: Vec<super::sample::FunctionTime>,
}

pub trait FunctionProbe: Send + Sync {
    fn drain(&self) -> Option<FunctionWindow>;
}
