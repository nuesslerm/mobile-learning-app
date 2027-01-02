//! A blocking client of the rca agent API (`GET /agent/v1/socket`, `docs/solutions/architecture/rca-client-parts.md`), the one thing every mapper
//! (`t3 serve`, an Orca mapper) reaches the service through. It knows the envelopes (`agent-api-proto`) and no method: a caller names the
//! method of each call and the one that opens each subscription, in the words of the group crate it uses.
//!
//! - `Client::call` returns a request's result, or an `Error` whose code is the service's own, or one of `error::code::ALL`.
//! - `Client::subscribe` keeps a stream (`Subscribe`) that `Client::next_event` delivers once and in order, across socket drops.
//! - ws:// only: there is no TLS here, the service is reached over loopback or the tailnet.

mod infrastructure;

pub use infrastructure::client::{Backoff, Client, Config, Subscribe};
pub use infrastructure::connection::SOCKET_PATH;
pub use infrastructure::error::{code, Error};

pub use infrastructure::{client, error};
