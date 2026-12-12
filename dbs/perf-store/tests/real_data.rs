//! The perf-store on a report printed over real runs: hosted android runs and one local React render run.
//! `spans` and `resources` are empty in every real run, so those two records are covered by the unit tests only.
use perf_store::application::ports::PerfReport;
use perf_store::application::report::PerfReportDocument;
use serde_json::Value;

const REAL: &str = include_str!("../ts/src/testing/real/perfReportDocument.json");

fn document() -> PerfReportDocument {
    serde_json::from_str(REAL).expect("the real document reads as a PerfReportDocument")
}

#[test]
fn given_the_real_report_document_when_read_and_written_back_then_no_field_is_lost() {
    let written: Value = serde_json::to_value(document()).unwrap();
    let mut original: Value = serde_json::from_str(REAL).unwrap();
    original.as_object_mut().unwrap().remove("ok");

    assert_eq!(written, original);
}

#[tokio::test]
async fn given_the_real_runs_when_stored_and_read_back_then_each_run_keeps_its_frames_and_profile() {
    let dir = std::env::temp_dir().join(format!("perf-store-real-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = perf_store::open(&dir.join("real.sqlite")).await.unwrap();

    for journey in document().reports {
        let report = PerfReport { run: journey.run.clone(), frames: journey.frames.clone(), profile: journey.profile.clone(), resources: None, spans: vec![] };
        store.write(&report).await.unwrap();

        let read = store.report(&journey.run.id).await.unwrap().expect("the run is stored");

        assert_eq!(read.run, report.run);
        assert_eq!(read.frames, report.frames);
        assert_eq!(read.profile.len(), report.profile.len());
    }
}

#[test]
fn given_the_real_regressions_when_summarised_then_the_document_summary_counts_them() {
    let doc = document();
    let verdicts = |v: &str| doc.reports.iter().flat_map(|r| &r.regressions).filter(|x| x.verdict == v).count() as i64;

    assert_eq!((doc.summary.regressed, doc.summary.improved, doc.summary.same), (verdicts("regressed"), verdicts("improved"), verdicts("same")));
}
