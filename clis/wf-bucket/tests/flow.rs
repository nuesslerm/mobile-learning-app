//! The flow tests of `wf cache`: they enter through the thin `wf-bucket` binary's argv, with `oci` replaced by a stub and the bucket
//! by a loopback fake behind a PAR URL.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/cache.rs"]
mod cache;

#[path = "flow/metrics.rs"]
mod metrics;

#[path = "flow/why.rs"]
mod why;

#[path = "flow/cache_events.rs"]
mod cache_events;

#[path = "flow/serve.rs"]
mod serve;

#[path = "flow/state.rs"]
mod state;

#[path = "flow/frame_history.rs"]
mod frame_history;
