//! One cache over a blob store, shared by every kind of cache entry (Nx task results, the pnpm store, later kinds).
//! `domain` is pure; `ports` is what it needs from outside; `adapters` implement the ports; `Cache` is the use case that ties a
//! budget, a breaker and a generation to a store, so a store that fails or runs out makes a run cold, never red.


pub mod infrastructure;
pub mod domain;

pub use infrastructure::cache::{Cache, Put, Skip, Writes};
pub use infrastructure::nx_server::{NxServer, Served};
pub use infrastructure::stores::Stores;
pub use infrastructure::sccache_server::SccacheServer;

pub use domain::{admin, placement, ports, storage_policy};

pub use infrastructure::{app_build, nx_server, pnpm, sccache_server, storage_guard, stores};
