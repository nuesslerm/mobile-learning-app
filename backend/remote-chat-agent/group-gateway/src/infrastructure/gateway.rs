//! The gateway as the service holds it: the use cases bound to one token store and one reroute table.
use crate::application::forward_request::{ForwardRequest, ForwardRequestHandler};
use crate::application::mint_token::{MintToken, MintTokenHandler, Minted};
use crate::application::ports::{Compressor, Ids, KeySource, TokenStore, Upstream, UpstreamReply};
use crate::application::release_token::{ReleaseToken, ReleaseTokenHandler};
use crate::application::replace_reroutes::{ReplaceReroutes, ReplaceReroutesHandler};
use crate::application::stages::{ApplyReroute, Headroom, Stage};
use crate::domain::{Inbound, Refusal, Reroute, Rule};
use std::sync::{Arc, RwLock};
use use_case::{blocking, UseCase};

pub enum Reply {
    Answer(UpstreamReply),
    Refused(Refusal),
}

pub struct Gateway {
    store: Arc<dyn TokenStore>,
    keys: Arc<dyn KeySource>,
    ids: Arc<dyn Ids>,
    reroutes: Arc<RwLock<Vec<Reroute>>>,
    forward: UseCase<ForwardRequest>,
}

impl Gateway {
    /// The pipeline: the reroute a token was pinned to, compression for the requests the rule of `headroom` matches (off when there is none), then
    /// credential injection.
    pub fn new(store: Arc<dyn TokenStore>, keys: Arc<dyn KeySource>, upstream: Arc<dyn Upstream>, ids: Arc<dyn Ids>, headroom: Option<(Rule, Arc<dyn Compressor>)>) -> Gateway {
        let mut stages: Vec<(Rule, Arc<dyn Stage>)> = vec![(Rule::any(), Arc::new(ApplyReroute))];
        if let Some((rule, compressor)) = headroom {
            stages.push((rule, Arc::new(Headroom::new(compressor))));
        }
        let forward = UseCase::bind(ForwardRequestHandler::new(store.clone(), keys.clone(), upstream, stages));
        Gateway { store, keys, ids, reroutes: Arc::default(), forward }
    }

    pub fn set_reroutes(&self, table: Vec<Reroute>) {
        let Ok(()) = blocking::UseCase::bind(ReplaceReroutesHandler::new(self.reroutes.clone())).run(ReplaceReroutes { table });
    }

    pub fn mint(&self, thread: &str, provider_id: &str) -> Option<Minted> {
        let handler = MintTokenHandler::new(self.store.clone(), self.keys.clone(), self.ids.clone(), self.reroutes.clone());
        let Ok(minted) = blocking::UseCase::bind(handler).run(MintToken { thread: thread.into(), provider_id: provider_id.into() });
        minted
    }

    pub fn release(&self, thread: &str) {
        let Ok(()) = blocking::UseCase::bind(ReleaseTokenHandler::new(self.store.clone())).run(ReleaseToken { thread });
    }

    pub async fn forward(&self, provider_id: &str, token: Option<&str>, inbound: Inbound) -> Reply {
        match self.forward.run(ForwardRequest { provider_id: provider_id.into(), token: token.map(Into::into), inbound }).await {
            Ok(answer) => Reply::Answer(answer),
            Err(refusal) => Reply::Refused(refusal),
        }
    }
}
