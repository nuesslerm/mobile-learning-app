//! Whether the CI runner is there, and how much waits for it.
use super::record;
use crate::application::ports::{Clock, MetricsStore, PortError, RunnerSource, SamplePublisher};
use crate::domain::sample::Sample;
use std::sync::{Arc, Mutex};
use use_case::{Handler, Message};

#[derive(Default)]
pub struct SampleRunner;

impl Message for SampleRunner {
    type Output = ();
    type Error = PortError;
}

pub struct SampleRunnerHandler {
    runner: Arc<dyn RunnerSource>,
    clock: Arc<dyn Clock>,
    store: Arc<dyn MetricsStore>,
    publisher: Arc<dyn SamplePublisher>,
    /// Since when the runner has not been busy (ms); none while it is.
    idle_since: Mutex<Option<i64>>,
}

impl SampleRunnerHandler {
    pub fn new(runner: Arc<dyn RunnerSource>, clock: Arc<dyn Clock>, store: Arc<dyn MetricsStore>, publisher: Arc<dyn SamplePublisher>) -> Self {
        Self { runner, clock, store, publisher, idle_since: Mutex::new(None) }
    }

    /// The CI runner's liveness, its queue and how long it has sat idle. When GitHub cannot be asked only `github_reachable` is 0: the
    /// rest is unknown, not zero.
    async fn samples(&self, now: i64) -> Vec<Sample> {
        let name = self.runner.name();
        let observed = match self.runner.observe().await {
            Ok(observed) => observed,
            Err(error) => {
                tracing::error!(runner = %name, error = %error, "sample.runner.github_failed");
                return vec![Sample::new(now, "runner", &name, "github_reachable", 0.0)];
            }
        };
        let idle_s = {
            let mut since = self.idle_since.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if observed.busy {
                *since = None;
                0.0
            } else {
                (now - *since.get_or_insert(now)) as f64 / 1000.0
            }
        };
        vec![
            Sample::new(now, "runner", &name, "listener_up", f64::from(u8::from(observed.listener_up))),
            Sample::new(now, "runner", &name, "github_reachable", 1.0),
            Sample::new(now, "runner", &name, "queued_jobs_waiting", observed.queued_jobs as f64),
            Sample::new(now, "runner", &name, "idle_seconds", idle_s),
        ]
    }
}

impl Handler<SampleRunner> for SampleRunnerHandler {
    async fn handle(&self, _: SampleRunner) -> Result<(), PortError> {
        let samples = self.samples(self.clock.now_ms()).await;
        record(self.store.as_ref(), self.publisher.as_ref(), samples).await
    }
}
