use super::ports::{Ids, KeySource, TokenStore};
use crate::domain::{provider, Grant, Provider, Reroute};
use rca_agent_core::bearers::token_digest;
use std::convert::Infallible;
use std::sync::{Arc, RwLock};
use use_case::blocking::{Handler, Message};

/// What every token starts with, so a leaked one is recognised for what it is.
pub const TOKEN_PREFIX: &str = "rcag_";

pub struct Minted {
    pub token: String,
    pub provider: &'static Provider,
}

/// Makes the token of a turn that starts now on `thread` for `provider_id`, with the reroute table of this moment fixed in it (each request is
/// matched against it by the model it names). Any token the thread had is gone. A reroute whose target the gateway holds no key for is left out.
pub struct MintToken {
    pub thread: String,
    pub provider_id: String,
}

impl Message for MintToken {
    /// None when the gateway holds no key for the provider the turn calls: that turn is not routed, and keeps its own login.
    type Output = Option<Minted>;
    type Error = Infallible;
}

pub struct MintTokenHandler {
    store: Arc<dyn TokenStore>,
    keys: Arc<dyn KeySource>,
    ids: Arc<dyn Ids>,
    reroutes: Arc<RwLock<Vec<Reroute>>>,
}

impl MintTokenHandler {
    pub fn new(store: Arc<dyn TokenStore>, keys: Arc<dyn KeySource>, ids: Arc<dyn Ids>, reroutes: Arc<RwLock<Vec<Reroute>>>) -> Self {
        Self { store, keys, ids, reroutes }
    }

    fn mint(&self, MintToken { thread, provider_id }: MintToken) -> Option<Minted> {
        let from = provider(&provider_id)?;
        self.keys.key(from)?;
        let reroutes = {
            let table = self.reroutes.read().unwrap_or_else(|e| e.into_inner());
            table.iter().filter(|r| r.provider == provider_id && provider(&r.to_provider).is_some_and(|p| self.keys.key(p).is_some())).cloned().collect()
        };
        self.store.remove_thread(&thread);
        let token = format!("{TOKEN_PREFIX}{}", self.ids.token());
        self.store.put(token_digest(&token), Grant { thread, provider: provider_id, reroutes });
        Some(Minted { token, provider: from })
    }
}

impl Handler<MintToken> for MintTokenHandler {
    fn handle(&mut self, message: MintToken) -> Result<Option<Minted>, Infallible> {
        Ok(self.mint(message))
    }
}
