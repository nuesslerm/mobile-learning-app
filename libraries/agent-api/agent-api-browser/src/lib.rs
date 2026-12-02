//! The browser group of the agent API: each method forwards the params it lists to the executor action it names (`exec-browser`), so the service
//! keeps no browser and no page. A page belongs to a `key`: the caller's own `key`, else its `thread`, else its `workspace`, so two threads of one
//! workspace do not share a page unless they say so. The group answers `BROWSER_DISABLED` for every method unless the service was started with the
//! browser on (`RCA_BROWSER`), because Chromium needs memory the VM does not yet have to spare (`docs/gaps/vm-memory-saturation.md`).
//! Neutral names: snake_case fields.

mod domain;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::types::*;
