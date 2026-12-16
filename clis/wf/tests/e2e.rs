//! The e2e tests of `wf`: journeys that need a real dependency the flow tests double, entering through the built binary's argv.
#[allow(dead_code)]
#[path = "flow/support/mod.rs"]
mod support;

#[path = "e2e/browser.rs"]
mod browser;

#[path = "e2e/fuzzer.rs"]
mod fuzzer;
