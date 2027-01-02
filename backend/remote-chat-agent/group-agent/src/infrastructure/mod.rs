//! The groups as the agent API serves them, and where a CLI runs.

mod answers;
pub mod host;
pub mod lifecycle;
pub mod queue;
pub mod requests;
pub mod runner;
pub mod threads;

#[cfg(test)]
mod contract;
