//! The shared redaction cases (`libraries/logging/cases.json`), run against the Rust redactor.

use serde_json::Value;
use std::path::PathBuf;
use telemetry::redact::{key_is_sensitive, Redactor};

fn cases() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../libraries/logging/cases.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap().to_string()
}

#[test]
fn given_the_shared_cases_when_the_rust_redactor_runs_them_then_every_one_holds() {
    let cases = cases();

    let keys: Vec<(String, bool)> = cases["keys"].as_array().unwrap().iter().map(|c| (text(c, "name"), key_is_sensitive(&text(c, "name")))).collect();
    let scrubbed: Vec<(String, String)> = cases["scrub"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let secrets = c["secrets"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string());
            (text(c, "what"), Redactor::from_values(secrets).scrub(&text(c, "input")).into_owned())
        })
        .collect();
    let fields: Vec<(String, String)> =
        cases["fields"].as_array().unwrap().iter().map(|c| (text(c, "what"), Redactor::default().field(&text(c, "key"), &text(c, "value")).into_owned())).collect();

    let want_keys: Vec<(String, bool)> = cases["keys"].as_array().unwrap().iter().map(|c| (text(c, "name"), c["sensitive"].as_bool().unwrap())).collect();
    let want = |section: &str| -> Vec<(String, String)> { cases[section].as_array().unwrap().iter().map(|c| (text(c, "what"), text(c, "output"))).collect() };
    assert_eq!(keys, want_keys);
    assert_eq!(scrubbed, want("scrub"));
    assert_eq!(fields, want("fields"));
}
