//! What a provider receives when a CLI calls the gateway: the address, and the credential in the header that provider reads.
use crate::domain::Inbound;
use crate::testing::{CountingIds, FixedKeys, MemoryTokens, ScriptedUpstream};
use crate::{Gateway, Reply};
use std::sync::Arc;

#[tokio::test]
async fn given_a_bearer_provider_when_a_request_goes_on_then_the_key_is_an_authorization_header_and_the_query_is_kept() {
    // Given a token for OpenAI
    let upstream = ScriptedUpstream::streaming(&["ok"]);
    let keys = Arc::new(FixedKeys(vec![("GATEWAY_OPENAI_API_KEY", "sk-real-openai-key")]));
    let gateway = Gateway::new(Arc::new(MemoryTokens::default()), keys, upstream.clone(), Arc::new(CountingIds::default()), None);
    let minted = gateway.mint("t1", "openai").unwrap();
    // When the CLI calls /responses with its token as a bearer and a query
    let call = Inbound { method: "POST".into(), path: "/responses".into(), query: Some("a=1".into()), headers: vec![("Authorization".into(), format!("Bearer {}", minted.token))], body: b"{}".to_vec() };
    let answered = gateway.forward("openai", Some(&minted.token), call).await;
    // Then the provider got the key as the only authorization, at its address with the query
    assert!(matches!(answered, Reply::Answer(_)));
    let sent = &upstream.seen()[0];
    assert_eq!(sent.url(), "https://api.openai.com/v1/responses?a=1");
    assert_eq!(sent.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case("authorization")).map(|(_, v)| v.as_str()).collect::<Vec<_>>(), ["Bearer sk-real-openai-key"]);
}
