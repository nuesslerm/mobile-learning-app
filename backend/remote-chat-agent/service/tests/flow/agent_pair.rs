//! Pairing in the service: an operator asks for a code, a device redeems it for a bearer, and the bearer is then one of the service's own.
use crate::harness::{get, post, service, Env, Options};
use axum::http::StatusCode;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_invite_when_a_device_redeems_it_then_it_gets_a_bearer_once_and_a_second_try_or_a_wrong_code_is_refused() {
    // Given a service and a code its operator asked for with the service secret
    let svc = service(&Env::new(&[]), Options::default());
    let refused = svc.send(post("/agent/v1/pair/invites").json(json!({}))).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "no secret, no invite");
    let invite = svc.send(post("/agent/v1/pair/invites").secret().json(json!({}))).await;
    assert_eq!(invite.status, StatusCode::CREATED, "{}", invite.text());
    let code = invite.json()["code"].as_str().unwrap().to_string();
    assert!(invite.json()["expiresAt"].as_str().unwrap().ends_with('Z'));

    // When the device redeems it with no secret of its own, Then it gets a labelled bearer whose token the service knows
    let redeemed = svc.send(post("/agent/v1/pair/redeem").json(json!({ "code": code, "label": "phone" }))).await;
    assert_eq!(redeemed.status, StatusCode::CREATED, "{}", redeemed.text());
    let body = redeemed.json();
    assert_eq!(body["label"], json!("phone"));
    let token = body["token"].as_str().unwrap();
    assert!(token.starts_with("rcab_"), "{token}");
    let listed = svc.send(get("/agent/v1/bearers").secret()).await;
    assert_eq!(listed.json()["bearers"][0]["label"], json!("phone"));

    // And the code is used up, and a code nobody issued is refused
    for code in [code.as_str(), "ffffffffffff", ""] {
        let again = svc.send(post("/agent/v1/pair/redeem").json(json!({ "code": code }))).await;
        assert_eq!((again.status, again.json()["code"].clone()), (StatusCode::UNAUTHORIZED, json!("UNAUTHORIZED")));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_reader_password_when_two_phones_pair_then_each_gets_its_own_token() {
    let password = "test-only-reader-password";
    let svc = service(&Env::new(&[("RCA_READER_PASSWORD", password)]), Options::default());
    let request = || post("/agent/v1/pair/redeem").json(json!({"password": password, "label": "Reader"}));
    let first = svc.send(request()).await;
    let second = svc.send(request()).await;
    assert_eq!(first.status, StatusCode::CREATED);
    assert_eq!(second.status, StatusCode::CREATED);
    assert_ne!(first.json()["token"], second.json()["token"]);
    assert!(!first.text().contains(password));
    for body in [json!({"password":"wrong"}), json!({"code":password}), json!({"password":password,"code":""})] {
        assert_eq!(svc.send(post("/agent/v1/pair/redeem").json(body)).await.status, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(svc.send(get("/agent/v1/bearers").header("authorization", &format!("Bearer {password}"))).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_an_unconfigured_or_short_password_when_pairing_then_no_token_is_issued() {
    for password in ["", "too-short"] {
        let svc = service(&Env::new(&[("RCA_READER_PASSWORD", password)]), Options::default());
        let reply = svc.send(post("/agent/v1/pair/redeem").json(json!({"password": password}))).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_local_serve_proxy_when_reader_connects_then_only_the_configured_identity_can_pair() {
    let owner = "owner@example.com";
    let svc = service(&Env::new(&[("RCA_BIND", "127.0.0.1"), ("RCA_READER_TAILSCALE_LOGIN", owner)]), Options::default());
    let request = || post("/agent/v1/pair/redeem");
    let trusted = || request().header("tailscale-user-login", owner);
    let body = json!({"tailscale":true, "label":"Reader"});
    let paired = svc.send(trusted().json(body.clone())).await;
    assert_eq!(paired.status, StatusCode::CREATED);
    assert_eq!(paired.json()["label"], "Reader");
    for invalid in [
        request(), request().header("tailscale-user-login", "other@example.com"),
        trusted().from([192, 0, 2, 1]), trusted().header("origin", "https://example.com"),
        trusted().header("tailscale-user-login", "other@example.com"),
    ] {
        assert_eq!(svc.send(invalid.json(body.clone())).await.status, StatusCode::UNAUTHORIZED);
    }
    for invalid in [json!({"tailscale":owner}), json!({"tailscale":true,"code":""}), json!({"tailscale":false})] {
        assert_eq!(svc.send(trusted().json(invalid)).await.status, StatusCode::UNAUTHORIZED);
    }
    for (bind, login) in [("0.0.0.0", owner), ("127.0.0.1", "")] {
        let disabled = service(&Env::new(&[("RCA_BIND", bind), ("RCA_READER_TAILSCALE_LOGIN", login)]), Options::default());
        assert_eq!(disabled.send(trusted().json(body.clone())).await.status, StatusCode::UNAUTHORIZED);
    }
}
