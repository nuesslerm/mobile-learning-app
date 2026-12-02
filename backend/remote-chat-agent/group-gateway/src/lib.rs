//! The model gateway (plan G2): the CLIs at the workspace host call it with a per-turn token, and it calls the model providers with the key it
//! holds. `Gateway::handle` runs the request stages whose rule matches; the token store, the keys, the upstream and the compression sidecar are ports.
mod application;

pub mod domain;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use domain::{provider, provider_for_driver, Auth, Facts, Grant, Inbound, Outbound, Protocol, Provider, Refusal, Reroute, Rule, PROVIDERS};
pub use application::egress::{Destination, EgressPolicy};
pub use application::gateway::{Gateway, Minted, Reply, TOKEN_PREFIX};
pub use application::ports::{ByteStream, Compressor, Ids, KeySource, TokenStore, Upstream, UpstreamReply};
pub use application::stages::{Context, Headroom, InjectCredential, ApplyReroute, Stage};

pub use application::{egress, gateway, ports, stages};
