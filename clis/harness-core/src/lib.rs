//! What every device harness shares: the command table and Lua script API over a `Device` (`device`), the run engine and its
//! `Platform` trait (`run`, `platform`), goldens, run reports, traces, spans, recordings, and the local servers a run stands up.
//! The Android and browser harnesses (`harness-android`, `harness-browser`) implement `Platform` and `Device` on top of it, and the
//! flow harness (`harness-flow`) builds its runner and goldens on the same core.

mod domain;
mod infrastructure;

pub use domain::{pixelmatch, trace};

pub use infrastructure::{android_logs, browser_debug, device, export_site, golden, platform, run, run_report, run_stop, spans, staticd, test_goldens, video_check};
