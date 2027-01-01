use serde_json::{json, Value};
use telemetry::{model::Invocation, redact::Redactor, testing::InMemoryMetricsSink};
fn cases() -> Vec<Value> {
    serde_json::from_str(include_str!("../../contracts/cases.json")).unwrap()
}
fn check(index: usize) {
    let case = &cases()[index];
    let actual = Invocation::decode(case["record"].clone(), &Redactor::from_values([]));
    assert_eq!(actual.is_ok(), case["valid"].as_bool().unwrap());
}
include!("fixtures/model_cases.rs");

#[test]
fn given_old_result_when_read_then_pin_and_absent_values_survive() {
    let record = cases()[0]["record"].clone();
    let observation = Invocation::decode(record.clone(), &Redactor::from_values([])).unwrap();
    assert_eq!(observation.contract(), Some("1.0.0"));
    assert_eq!(observation.metadata(), &record);
    assert_eq!(observation.first_text_ms(), None);
    let sink = InMemoryMetricsSink::default();
    observation.metrics(&sink, std::time::UNIX_EPOCH).unwrap();
    assert_eq!(sink.batches()[0].len(), 1);
    assert_eq!(sink.batches()[0][0].value, 80.);
}

#[test]
fn given_metadata_containing_a_secret_when_decoding_then_drop_the_record_without_echoing_it() {
    let mut record = cases()[1]["record"].clone();
    record["candidate"] = json!("label-registered-secret");
    let result = Invocation::decode(record, &Redactor::from_values(["registered-secret".into()]));
    assert_eq!(result.err(), Some("redacted invocation field"));
}

#[test]
fn given_progress_when_the_first_delta_follows_activity_then_measure_from_dispatch() {
    let mut progress = telemetry::model::Progress::starting(100);
    progress.activity(104);
    progress.text(125);
    progress.text(145);
    progress.input = Some(0);
    progress.finished = true;
    let item = progress
        .observation(
            json!({"invocation":"a","provider":"opencode","method":"stream","requested_model":"fixture"}),
            160,
            false,
            &Redactor::from_values([]),
        )
        .unwrap();
    assert_eq!(item.first_activity_ms(), Some(4));
    assert_eq!(item.first_text_ms(), Some(25));
    assert_eq!(item.input(), Some(0));
    assert_eq!(item.output(), None);
    assert_eq!(item.duration_ms(), Some(60));
}
