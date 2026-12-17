//! Orca's transport, authentication and first methods through the real `orca-serve`: the transport over loopback with rca doubled, the thin
//! binary against a fake agent API, and a phone-side client built from the primitives the recorded vectors pin. Given/When/Then in each test.
#[path = "flow_units/testing/binary.rs"]
mod binary;
#[path = "flow_units/testing/devices.rs"]
mod devices;
#[path = "flow_units/testing/follow.rs"]
mod follow;
#[path = "flow_units/testing/status.rs"]
mod status;
#[path = "flow/support/mod.rs"]
mod support;
#[path = "flow_units/testing/table.rs"]
mod table;
#[path = "flow_units/testing/transport.rs"]
mod transport;
#[path = "flow_units/testing/web.rs"]
mod web;
