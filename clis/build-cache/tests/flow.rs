//! The flow tests of `wf cache` and `wf bucket serve`: they enter through the thin `build-cache` binary's argv, with the stores as loopback fakes.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/cache.rs"]
mod cache;

#[path = "flow/metrics.rs"]
mod metrics;

#[path = "flow/cache_events.rs"]
mod cache_events;

#[path = "flow/serve.rs"]
mod serve;
