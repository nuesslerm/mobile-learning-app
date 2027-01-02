//! One prompt to rca's ladder: a deadline per attempt, a retry of the transient failures, one error shape (`SPEC.md`).
mod infrastructure;

pub use infrastructure::ask::{ask, ask_over, Failure, Options, Transport};
