//! The flow tests of `wf lib`: they enter through the thin `wf-lib` binary's argv, in a throwaway git repository, with the registry served from the checkout's `registry/` over loopback (`PublicReads`), and real `cargo`.
#[path = "flow/support/mod.rs"]
mod support;

#[path = "flow/outdated.rs"]
mod outdated;
#[path = "flow/release.rs"]
mod release;
#[path = "flow/retarget.rs"]
mod retarget;
#[path = "flow/status.rs"]
mod status;
