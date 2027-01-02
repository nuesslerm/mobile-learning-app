//! The `browser` group of the agent API: each method of the contract asked of the executor that owns the workspace (`BrowserGroup`: the service keeps no
//! browser, no page and no address policy; the executor validates every address). Every method answers `BROWSER_DISABLED` unless the group was built
//! with the browser on, which the service does only when `RCA_BROWSER` says so: Chromium needs memory the VM does not yet have to spare.
mod application;
mod infrastructure;

pub use infrastructure::group::{BrowserGroup, SERVED};
