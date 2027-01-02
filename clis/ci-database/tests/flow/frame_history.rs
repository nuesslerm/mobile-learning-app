use serde_json::{json, Value};
use std::path::Path;
use ci_database::frame_history::{self, FrameQuery, SeriesCount};

fn android_report() -> Value {
    json!({
        "ok": true, "commit": "abcdef", "recordedAt": "2026-12-03T19:30:00Z",
        "env": { "platform": "android", "device": "sim", "journey": "tamil-review", "journeyVersion": 2 },
        "metrics": { "android.loopGrowthBytes": { "unit": "bytes", "median": -20, "min": -22, "max": -18, "values": [-22, -18] } },
        "memorySamplesBytes": [[50, 28], [50, 32]]
    })
}

fn growth(path: &Path) -> Vec<(String, f64)> {
    let query = FrameQuery { metrics: vec!["android.loopGrowthBytes".into()], ..FrameQuery::default() };
    let mut found: Vec<_> = frame_history::trend(&[path], &query).unwrap().into_iter().map(|p| (p.run.source, p.metric.median)).collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[test]
fn given_local_and_hosted_reports_when_synced_twice_then_samples_remain_separate_and_unique() {
    let (report, temp) = (android_report(), tempfile::tempdir().unwrap());
    let path = temp.path().join("rows.sqlite");
    assert_eq!(frame_history::import(&path, &report, None, None).unwrap(), 1);
    assert_eq!(frame_history::import(&path, &report, Some("12"), Some("sdk-emulator-480x1040-60hz")).unwrap(), 1);
    assert_eq!(frame_history::import(&path, &report, Some("12"), Some("sdk-emulator-480x1040-60hz")).unwrap(), 0);
    let merged = temp.path().join("merged.sqlite");
    assert_eq!(frame_history::copy(&merged, &path, true).unwrap(), 1);
    assert_eq!(frame_history::copy(&merged, &path, false).unwrap(), 1);
    assert_eq!(frame_history::copy(&merged, &path, false).unwrap(), 0);
    assert_eq!(growth(&merged), [("ci".to_string(), -20.0), ("local".to_string(), -20.0)]);
    let kept = frame_history::report(&merged, "local//android/sim/tamil-review/2026-12-03T19:30:00Z/abcdef").unwrap().unwrap();
    assert_eq!(kept.frames.unwrap().memory_json.as_deref(), Some("[[50,28],[50,32]]"));
    assert_eq!(kept.run.journey_version, 2);
}

#[test]
fn given_an_ios_report_when_imported_then_its_samples_and_series_counts_are_kept() {
    let report = json!({
        "ok": true, "commit": "abcdef", "recordedAt": "2026-12-03T19:30:00Z",
        "env": { "platform": "ios", "device": "sim", "journey": "tamil-review", "journeyVersion": 1 },
        "metrics": { "ios.hitches": { "unit": "ms", "median": 2.0, "min": 1.0, "max": 3.0, "values": [1.0, 3.0] } }
    });
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.sqlite");
    frame_history::import(&path, &report, None, None).unwrap();
    let points = frame_history::trend(&[&path], &FrameQuery::default()).unwrap();
    assert_eq!((points[0].metric.name.as_str(), points[0].metric.samples.clone()), ("ios.hitches", vec![1.0, 3.0]));
    assert_eq!(frame_history::series_counts(&path).unwrap(), [SeriesCount { source: "local".into(), platform: "ios".into(), profile: "sim".into(), metrics: 1, runs: 1 }]);
}

#[test]
fn given_a_timestamp_when_converted_to_seconds_and_back_then_it_is_unchanged() {
    assert_eq!(frame_history::epoch("1970-01-01T00:00:00Z"), Some(0));
    for stamp in ["2026-12-03T19:30:05Z", "2024-02-29T23:59:59Z"] {
        assert_eq!(frame_history::iso(frame_history::epoch(stamp).unwrap()), stamp);
    }
}
