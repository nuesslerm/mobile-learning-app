//! The front doors of the two groups of use cases, and the event log that lives in the process.

pub mod engine;
pub mod memory_store;
pub mod orchestrator;

#[cfg(test)]
mod engine_contract;
#[cfg(test)]
mod orchestrator_contract;
