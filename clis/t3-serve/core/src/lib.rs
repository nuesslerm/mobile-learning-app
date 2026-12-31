//! The T3-compatible server's core: `domain` decides, `application` holds one use case per request behind the `ports` it needs, and
//! `infrastructure` has the front door and the RPC session. It does no I/O: adapters (`t3-store`, `t3-http`, the root crate's clock, ids, log
//! and catalog) implement the ports and the root crate wires them.
pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(feature = "testing")]
pub mod testing;

pub use application::core::{EnvironmentInfo, Parts, Principal, Refusal};
pub use application::{engine::Engine, ports};
pub use infrastructure::rpc;
pub use infrastructure::service::{mint_pairing, Service};
