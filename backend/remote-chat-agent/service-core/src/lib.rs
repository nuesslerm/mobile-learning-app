//! The service's use cases and rules, free of transports: `domain` (the agent CLIs and models, the settings, request validation, the voice-edit
//! grammar, small text helpers), `application` (the use cases, and the ports they reach the machine through: the environment, the files, programs,
//! HTTP services) and `infrastructure` (the front doors that run them, and the adapters over the thread engine). Nothing here opens a file, a socket
//! or a process; `rca-service` implements the ports and serves the routes.
//!
//! Layers (enforced by `pnpm run arch:services`): `domain` <- `application` <- `infrastructure`.

pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
