//! For a package's flow test: which use cases ran, read from the trace. Keep such a test in a binary of its own: `tracing` remembers for the
//! whole process that a span had no listener when a test without one opened it first.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::Layer;

/// The use cases run on this thread while the guard of [`Traced::watch`] lives.
#[derive(Clone, Default)]
pub struct Traced(Arc<Mutex<Vec<(Id, Run)>>>);

#[derive(Default)]
struct Run {
    use_case: String,
    outcome: String,
}

impl Visit for Run {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let text = format!("{value:?}").trim_matches('"').to_string();
        match field.name() {
            "app.use_case" => self.use_case = text,
            "app.outcome" => self.outcome = text,
            _ => {}
        }
    }
}

impl<S: tracing::Subscriber> Layer<S> for Traced {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, _: Context<'_, S>) {
        if attributes.metadata().name() == "app" {
            let mut run = Run::default();
            attributes.record(&mut run);
            self.0.lock().unwrap().push((id.clone(), run));
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, _: Context<'_, S>) {
        // The registry gives an id of a closed span out again: the newest run with it is the open one.
        if let Some((_, run)) = self.0.lock().unwrap().iter_mut().rev().find(|(own, _)| own == id) {
            values.record(run);
        }
    }
}

impl Traced {
    pub fn watch(&self) -> DefaultGuard {
        tracing::subscriber::set_default(tracing_subscriber::registry().with(self.clone()))
    }

    /// Each use case that has answered, with the outcomes of its runs. A run still open or given up is left out.
    pub fn answered(&self) -> BTreeMap<String, Vec<String>> {
        let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (_, run) in self.0.lock().unwrap().iter().filter(|(_, run)| run.outcome != "cancelled") {
            by_name.entry(run.use_case.clone()).or_default().push(run.outcome.clone());
        }
        by_name
    }
}
