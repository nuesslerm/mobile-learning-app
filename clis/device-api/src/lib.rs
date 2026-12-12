//! The device command table and the verb names of `wf android` and `wf browser`, apart from the drivers, so a gate that only reads names does not build them.
mod domain;

pub use domain::device_api::*;
pub use domain::verbs::{ANDROID_VERBS, BROWSER_VERBS};
