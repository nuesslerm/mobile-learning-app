//! The preview actions of the executor contract: the workspace's dev server, started, listed and stopped where the workspace is. A started
//! server listens on a port the caller names inside `PORT_MIN..=PORT_MAX`, runs in its own process group in a directory under the root, and
//! inherits only `INHERITED_ENV` from the executor (no token, no proxy): what else it sees the request names. `device_*` and `browser_*` need a
//! real emulator or browser and are not part of the contract (`docs/gaps/preview-device-browser-actions-not-built.md`).

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
