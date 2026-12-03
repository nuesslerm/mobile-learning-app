//! The wire of T3 Code at protocol 2 (protocol.md of docs/plans/t3-parity): pure data, no I/O. Shapes marked "recorded later" in
//! the plan are our reading of the source until the phase-0 goldens settle them; they live here and nowhere else.

mod domain;

pub const ORCHESTRATION_PROTOCOL_VERSION: u32 = 2;
pub const ORCHESTRATION_PROTOCOL_PARAM: &str = "orchestrationProtocol";

pub use domain::{environment, history, payload, rows, rpc, runs, scopes, time, view_preferences, wire};
