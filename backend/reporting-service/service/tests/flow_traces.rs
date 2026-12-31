//! What the service leaves in the trace when it answers and when it sweeps. A binary of its own, as `use_case::testing` asks.
#[allow(dead_code)]
#[path = "flow/harness.rs"]
mod harness;

use harness::{get, observed, Doubles, ScriptedRunner, World};
use reporting_core::domain::schedule::Intervals;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use use_case::testing::Traced;

const OFTEN: Duration = Duration::from_millis(20);

#[tokio::test]
async fn given_a_traced_service_when_every_report_is_read_and_every_sweep_has_run_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a service with a runner to watch and a Docker engine without containers, and what it traces
    let traced = Traced::default();
    let _watching = traced.watch();
    let world = World::new().await;
    world.engine.0.lock().unwrap().df = json!({ "Containers": [] });
    let app = world.app(Doubles { runner: Some(Arc::new(ScriptedRunner::new(vec![observed(true, false, 0)]))), ..Default::default() });

    // When every report is read, one of them with a window that does not exist, and every sweep has run
    for path in ["/health", "/api/metrics/current", "/api/metrics/series", "/api/metrics/series?window=never", "/api/headroom", "/api/plans", "/api/plans/none", "/api/runs/none"] {
        get(&app, path).await;
    }
    let scheduler = app.start_sampling(Intervals { containers: OFTEN, host: OFTEN, runner: OFTEN, storage: OFTEN, prune: OFTEN });
    let _ = waits::wait_until_async("every sweep has run", Duration::from_secs(5), async || (traced.answered().len() == 12).then_some(())).await;
    scheduler.stopped().await;

    // Then each use case is in the trace under its own name
    let answered = traced.answered();
    let names: Vec<_> = answered.keys().map(String::as_str).collect();
    assert_eq!(names, ["CountSamples", "CurrentSamples", "Headroom", "ListPlans", "MetricSeries", "PruneSamples", "SampleContainers", "SampleHost", "SampleRunner", "SampleStorage", "ShowPlan", "ShowRun"]);
    // and only the question that was refused is an error
    assert_eq!(answered["MetricSeries"], ["ok", "error"]);
    assert!(answered.iter().filter(|(name, _)| *name != "MetricSeries").all(|(_, outcomes)| outcomes.iter().all(|outcome| outcome == "ok")), "{answered:?}");
}

#[tokio::test]
async fn given_a_docker_engine_that_cannot_be_reached_when_the_sweeps_run_then_the_sweeps_that_ask_it_are_errors() {
    // Given a service whose Docker socket does not exist
    let traced = Traced::default();
    let _watching = traced.watch();
    let world = World::new().await;
    let app = world.app(Doubles { socket: Some("/nonexistent/docker.sock".into()), ..Default::default() });

    // When the container and storage sweeps have each run
    let scheduler = app.start_sampling(Intervals { containers: OFTEN, host: OFTEN, runner: OFTEN, storage: OFTEN, prune: OFTEN });
    let _ = waits::wait_until_async("both sweeps have run", Duration::from_secs(5), async || ["SampleContainers", "SampleStorage"].iter().all(|name| traced.answered().contains_key(*name)).then_some(())).await;
    scheduler.stopped().await;

    // Then the trace says they failed
    let answered = traced.answered();
    for sweep in ["SampleContainers", "SampleStorage"] {
        assert!(answered[sweep].iter().all(|outcome| outcome == "error"), "{answered:?}");
    }
}
