//! One cache over a blob store, shared by every kind of cache entry (results of targets, compiler output).
//! `domain` is pure; `ports` is what it needs from outside; `adapters` implement the ports; `Cache` is the use case that ties a
//! budget, a breaker and a generation to a store, so a store that fails or runs out makes a run cold, never red.


pub mod infrastructure;
pub mod domain;

pub use infrastructure::cache::{Cache, Put, Skip, Writes};
pub use infrastructure::target_server::{TargetServer, Served};
pub use infrastructure::stores::Stores;
pub use infrastructure::compile_server::CompileServer;

pub use domain::{admin, placement, ports};

pub use infrastructure::{target_server, compile_server, stores};
