//! The browser actions of the executor contract: a headless Chromium run where the workspace is, one page per key (a thread or a workspace), opened,
//! navigated, read, driven with the pointer and keyboard, and closed. The executor keeps at most `MAX_PAGES` pages (Chromium is the heavy part of a
//! VM with no swap, `docs/gaps/vm-memory-saturation.md`) and closes a page idle for `IDLE_MS`. An address is validated here, before any browser starts:
//! http or https, no credentials, and a host that is no internal name and, by the executor's own test of an address (it holds the sockets), no loopback,
//! unspecified, link-local, private, shared-address or metadata address, unless the executor's own `Policy` names `host:port`. The executor checks the
//! same rule again for every request the page makes.

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
