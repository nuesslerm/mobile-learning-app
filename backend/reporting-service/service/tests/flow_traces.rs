//! What the service leaves in the trace when it answers and when it sweeps. A binary of its own: `tracing` remembers for the whole process that a
//! span had no listener when a test without one opened it first.
#[allow(dead_code)]
#[path = "flow/harness.rs"]
mod harness;

use harness::{get, observed, Doubles, ScriptedRunner, World};
use reporting_core::domain::schedule::Intervals;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

const OFTEN: Duration = Duration::from_millis(20);

/// The outcome of every `app.*` span, by name, as last recorded.
#[derive(Clone, Default)]
struct UseCases(Arc<Mutex<BTreeMap<u64, Read>>>);

#[derive(Clone, Default)]
struct Read {
    name: String,
    outcome: String,
}

impl Visit for Read {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let text = format!("{value:?}").trim_matches('"').to_string();
        match field.name() {
            "app.use_case" => self.name = text,
            "app.outcome" => self.outcome = text,
            _ => {}
        }
    }
}

impl<S: tracing::Subscriber> Layer<S> for UseCases {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, _: Context<'_, S>) {
        if attributes.metadata().name() == "app" {
            let mut read = Read::default();
            attributes.record(&mut read);
            self.0.lock().unwrap().insert(id.into_u64(), read);
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, _: Context<'_, S>) {
        if let Some(read) = self.0.lock().unwrap().get_mut(&id.into_u64()) {
            values.record(read);
        }
    }
}

impl UseCases {
    /// Each use case that has answered, with its outcomes.
    fn answered(&self) -> BTreeMap<String, Vec<String>> {
        let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for read in self.0.lock().unwrap().values().filter(|read| read.outcome != "cancelled") {
            by_name.entry(read.name.clone()).or_default().push(read.outcome.clone());
        }
        by_name
    }
}

#[tokio::test]
async fn given_a_traced_service_when_every_report_is_read_and_every_sweep_has_run_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a service with a runner to watch, and what it traces
    let traced = UseCases::default();
    let _watching = tracing::subscriber::set_default(tracing_subscriber::registry().with(traced.clone()));
    let world = World::new().await;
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
