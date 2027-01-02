use serde_json::Value;
use telemetry_model::{model::Invocation, redact::Redactor};
fn cases() -> Vec<Value> {
    serde_json::from_str(include_str!("../../contracts/cases.json")).unwrap()
}
fn check(index: usize) {
    let case = &cases()[index];
    let actual = Invocation::decode(case["record"].clone(), &Redactor::from_values([]));
    assert_eq!(actual.is_ok(), case["valid"].as_bool().unwrap());
}
include!("fixtures/model_cases.rs");
