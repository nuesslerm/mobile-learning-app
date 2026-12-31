//! The model gateway (plan G2): the CLIs at the workspace host call it with a per-turn token, and it calls the model providers with the key it
//! holds. `Gateway::forward` runs the request stages whose rule matches; the token store, the keys, the upstream and the compression sidecar are ports.
mod application;
mod infrastructure;

pub mod domain;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::{provider, provider_for_driver, Auth, Facts, Grant, Inbound, Outbound, Protocol, Provider, Refusal, Reroute, Rule, PROVIDERS};
pub use domain::egress::{Destination, EgressPolicy};
pub use application::mint_token::{Minted, TOKEN_PREFIX};
pub use infrastructure::gateway::{Gateway, Reply};
pub use application::ports::{ByteStream, Compressor, Ids, KeySource, TokenStore, Upstream, UpstreamReply};
