//! The `preview`, `preview.sessions` and `preview.watch` groups of the agent API. `preview` is each method of the dev server family asked of the
//! executor that owns the workspace (`PreviewGroup`: the service keeps no process, no path and no port). `sessions::Previews` is the preview tabs
//! of the threads and the numbered `preview` stream of their changes; the tabs live in the service's memory, because the app draws the page, and
//! a restart is a new `epoch` that tells a caller to ask again. `group` answers the methods.
mod application;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use application::group::{PreviewGroup, PreviewSessionGroup, PreviewWatchGroup};
pub use application::ports::{Clock, Ids};
pub use application::sessions::{Failure, Previews};

pub use application::{group, ports, sessions};
