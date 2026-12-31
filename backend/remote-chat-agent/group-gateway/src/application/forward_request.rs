use super::ports::{KeySource, TokenStore, Upstream, UpstreamReply};
use super::stages::{Context, InjectCredential, Stage};
use crate::domain::{provider, Facts, Inbound, Outbound, Refusal, Rule};
use rca_agent_core::bearers::token_digest;
use std::sync::Arc;
use use_case::{Handler, Message};

/// Answers a request a CLI makes with its turn's token: runs the stages whose rule matches, injects the credential and calls the provider.
/// Every way it can fail ends the request: no token, a token of another provider, no key, a stage that refuses, a provider that does not answer.
pub struct ForwardRequest {
    pub provider_id: String,
    pub token: Option<String>,
    pub inbound: Inbound,
}

impl Message for ForwardRequest {
    /// The head, and the body as it arrives.
    type Output = UpstreamReply;
    type Error = Refusal;
}

pub struct ForwardRequestHandler {
    store: Arc<dyn TokenStore>,
    upstream: Arc<dyn Upstream>,
    stages: Vec<(Rule, Arc<dyn Stage>)>,
    credential: InjectCredential,
}

impl ForwardRequestHandler {
    /// `stages` run in order on the requests their rule matches; credential injection is always last.
    pub fn new(store: Arc<dyn TokenStore>, keys: Arc<dyn KeySource>, upstream: Arc<dyn Upstream>, stages: Vec<(Rule, Arc<dyn Stage>)>) -> Self {
        Self { store, upstream, stages, credential: InjectCredential::new(keys) }
    }
}

impl Handler<ForwardRequest> for ForwardRequestHandler {
    async fn handle(&self, ForwardRequest { provider_id, token, inbound }: ForwardRequest) -> Result<UpstreamReply, Refusal> {
        let Some(provider) = provider(&provider_id) else { return Err(Refusal::new(404, "GATEWAY_UNKNOWN_PROVIDER", format!("the gateway fronts no provider called {provider_id}"))) };
        let Some(token) = token.as_deref().filter(|t| !t.is_empty()) else { return Err(Refusal::new(401, "GATEWAY_TOKEN_MISSING", "the request carries no gateway token")) };
        let Some(grant) = self.store.get(&token_digest(token)) else {
            return Err(Refusal::new(401, "GATEWAY_TOKEN_DEAD", "the gateway token is no longer valid (its turn ended or the service restarted); start the turn again"));
        };
        if grant.provider != provider_id {
            return Err(Refusal::new(401, "GATEWAY_WRONG_SCOPE", format!("the gateway token is not for {provider_id}")));
        }
        let mut request = Outbound { provider, method: inbound.method, path: inbound.path, query: inbound.query, headers: inbound.headers, body: inbound.body, credentialed: false };
        let context = Context { grant: &grant };
        for (rule, stage) in &self.stages {
            let model = request.model();
            let facts = Facts { provider: &provider_id, route: &request.path, model: model.as_deref(), thread: &grant.thread };
            if rule.matches(&facts) {
                stage.apply(&mut request, &context).await?;
            }
        }
        self.credential.apply(&mut request, &context).await?;
        if !request.credentialed {
            return Err(Refusal::new(500, "GATEWAY_NOT_CREDENTIALED", "a request must carry the gateway's credential before it is sent"));
        }
        self.upstream.send(request).await.map_err(|why| Refusal::new(502, "GATEWAY_UPSTREAM_FAILED", format!("the provider did not answer: {why}")))
    }
}
