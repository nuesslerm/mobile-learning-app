//! Given the shared span contract, when Rust builds names and lists attribute keys, then they match `libraries/logging/spans.json`.
use serde_json::Value;
use std::collections::BTreeSet;
use telemetry::spans;

fn contract() -> Value {
    serde_json::from_str(include_str!("../../spans.json")).expect("the span contract is JSON")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("{key} is missing"))
}

#[test]
fn builds_every_example_name_of_the_contract() {
    let contract = contract();
    for example in contract["examples"].as_array().expect("examples") {
        let with = &example["with"];
        let built = match text(example, "span") {
            "app" => spans::app(text(with, "use_case")),
            "db" => spans::db(text(with, "store"), text(with, "op")),
            "http.client" => spans::http_client(text(with, "method"), text(with, "route")),
            "http.server" => spans::http_server(text(with, "method"), text(with, "route")),
            "llm" => spans::LLM_CHAT.to_string(),
            "ui.fcp" => spans::UI_FCP.to_string(),
            "ui.lcp" => spans::UI_LCP.to_string(),
            other => panic!("the contract has a span Rust does not build: {other}"),
        };
        assert_eq!(built, text(example, "name"));
    }
}

#[test]
fn names_exactly_the_attribute_keys_of_the_contract() {
    let contract = contract();
    let declared: BTreeSet<&str> = contract["spans"]
        .as_object()
        .expect("spans")
        .values()
        .flat_map(|s| s["attributes"].as_array().expect("attributes").iter().map(|a| a.as_str().expect("key")))
        .collect();
    let rust: BTreeSet<&str> = [
        spans::ATTR_INFERENCE_KIND,
        spans::ATTR_MODEL,
        spans::ATTR_USE_CASE,
        spans::ATTR_OUTCOME,
        spans::ATTR_DB_STORE,
        spans::ATTR_DB_OPERATION,
        spans::ATTR_HTTP_METHOD,
        spans::ATTR_HTTP_ROUTE,
        spans::ATTR_SCREEN,
        spans::ATTR_ROUTE,
        spans::ATTR_APP_VERSION,
        spans::ATTR_UPDATE_GROUP,
    ]
    .into();
    assert_eq!(rust, declared);
}
