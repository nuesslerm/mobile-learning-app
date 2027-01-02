//! What the reports leave in the trace. A binary of its own, as `use_case::testing` asks.
use ci_store::application::ports::CommitTitles;
use ci_store::application::report::{BuildCiReport, BuildCiReportHandler};
use ci_store::application::run_pages::{BuildRunPages, BuildRunPagesHandler, CiRunLevels};
use std::collections::BTreeMap;
use std::sync::Arc;
use use_case::testing::Traced;
use use_case::UseCase;

struct Untitled;

impl CommitTitles for Untitled {
    fn title_of(&self, _: &str) -> String {
        String::new()
    }
}

#[tokio::test]
async fn given_a_traced_store_when_its_reports_are_built_before_and_after_it_is_closed_then_each_use_case_is_a_span_with_its_outcome() {
    // Given an empty store, and what is traced
    let traced = Traced::default();
    let _watching = traced.watch();
    let dir = tempfile::tempdir().unwrap();
    let store = ci_store::open(&dir.path().join("ci.sqlite")).await.unwrap();
    let report = UseCase::bind(BuildCiReportHandler::new(store.clone()));
    let pages = UseCase::bind(BuildRunPagesHandler::new(store.clone(), Arc::new(Untitled)));
    let levels = CiRunLevels { idle_cpu_pct: 10.0, saturated_cpu_pct: 90.0, saturated_psi_pct: 10.0, sample_s: 1 };

    // When both are built, the store is closed and both are built again
    for close in [true, false] {
        let built = (report.run(BuildCiReport { generated_at: 0, source: "test".into() }).await.is_ok(), pages.run(BuildRunPages { want: 1, levels, generated_at: 0 }).await.is_ok());
        assert_eq!(built, (close, close));
        if close {
            store.close().await.unwrap();
        }
    }

    // Then each is in the trace under its own name, answered once and refused once
    let twice = || vec!["ok".to_string(), "error".to_string()];
    assert_eq!(traced.answered(), BTreeMap::from([("BuildCiReport".to_string(), twice()), ("BuildRunPages".to_string(), twice())]));
}
