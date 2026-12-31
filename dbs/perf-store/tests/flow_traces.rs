//! What the report leaves in the trace. A binary of its own, as `use_case::testing` asks.
use perf_store::application::report::{BaselineChoice, BuildPerfReports, BuildPerfReportsHandler};
use std::collections::BTreeMap;
use use_case::testing::Traced;
use use_case::UseCase;

#[tokio::test]
async fn given_a_traced_store_when_reports_are_built_with_and_without_a_known_baseline_then_the_use_case_is_a_span_with_its_outcome() {
    // Given an empty store, and what is traced
    let traced = Traced::default();
    let _watching = traced.watch();
    let dir = tempfile::tempdir().unwrap();
    let store = perf_store::open(&dir.path().join("perf.sqlite")).await.unwrap();
    let build = UseCase::bind(BuildPerfReportsHandler::new(store));
    let request = |baseline| BuildPerfReports { ci_run: None, journey: None, platform: None, baseline, threshold_pct: 10.0, trend: 5 };

    // When its reports are asked for, and then against a run it does not hold
    let answers = (build.run(request(BaselineChoice::Previous)).await.is_ok(), build.run(request(BaselineChoice::Run("gone".into()))).await.is_ok());

    // Then both runs are in the trace under the use case's name
    assert_eq!(answers, (true, false));
    assert_eq!(traced.answered(), BTreeMap::from([("BuildPerfReports".to_string(), vec!["ok".to_string(), "error".to_string()])]));
}
