//! The rca agent API's wire (`GET /agent/v1/socket`, `docs/solutions/architecture/rca-client-parts.md`): JSON text frames. A request is
//! `{id, method, params}`, answered by `{id, result}` or `{id, error: {code, message}}`; an event is `{event: {seq, thread, turn, type, ...}}`.
//! Pure: the service and every mapper parse and encode with these, and each capability group names its methods in its own crate.

mod domain;
#[cfg(feature = "testing")]
pub mod testing;

pub use domain::types::*;
