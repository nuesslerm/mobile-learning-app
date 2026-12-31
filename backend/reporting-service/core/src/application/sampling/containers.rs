//! What every container uses, whether it is healthy, and what killed one since the last look.
use super::record;
use crate::application::ports::{Clock, DockerEngine, MetricsStore, PortError, SamplePublisher};
use crate::domain::container;
use crate::domain::events::{notable, Notable};
use crate::domain::sample::Sample;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use use_case::{Handler, Message};

#[derive(Default)]
pub struct SampleContainers;

impl Message for SampleContainers {
    type Output = ();
    type Error = PortError;
}

pub struct SampleContainersHandler {
    docker: Arc<dyn DockerEngine>,
    clock: Arc<dyn Clock>,
    store: Arc<dyn MetricsStore>,
    publisher: Arc<dyn SamplePublisher>,
    /// Where the next look at Docker's events starts (ms).
    events_from: AtomicI64,
}

impl SampleContainersHandler {
    /// Docker's events count from now on.
    pub fn new(docker: Arc<dyn DockerEngine>, clock: Arc<dyn Clock>, store: Arc<dyn MetricsStore>, publisher: Arc<dyn SamplePublisher>) -> Self {
        let events_from = AtomicI64::new(clock.now_ms());
        Self { docker, clock, store, publisher, events_from }
    }

    async fn samples(&self, now: i64) -> Vec<Sample> {
        let asked = self.clock.now_ms();
        let listed = self.docker.list_containers().await;
        let docker_ms = (self.clock.now_ms() - asked) as f64;
        let containers = match listed {
            Ok(containers) => containers,
            Err(error) => {
                tracing::error!(error = %error, after_ms = docker_ms, "sample.containers.list_failed");
                return Vec::new();
            }
        };
        let outcomes = futures_util::future::join_all(containers.iter().map(|summary| async move {
            let name = summary.display_name();
            let health = summary.health();
            match self.docker.container_stats(&summary.id).await {
                Ok(stats) => (name, health, Some(stats)),
                Err(error) => {
                    tracing::error!(container = %name, error = %error, "sample.containers.stats_failed");
                    (name, health, None)
                }
            }
        }))
        .await;
        let mut samples = self.events(now).await;
        // How long the Docker daemon took to answer: it climbs before the daemon stops answering at all.
        samples.push(Sample::new(now, "host", "docker", "list_ms", docker_ms));
        for (name, health, stats) in outcomes {
            if let Some(health) = health {
                samples.push(Sample::new(now, "container", &name, "health", health));
            }
            let Some(stats) = stats else {
                samples.push(Sample::new(now, "container", &name, "absent", 1.0));
                continue;
            };
            let (used, limit) = container::memory_usage(&stats);
            samples.push(Sample::new(now, "container", &name, "cpu", container::cpu_percent(&stats)));
            samples.push(Sample::new(now, "container", &name, "memory", used));
            samples.push(Sample::new(now, "container", &name, "memory_limit", limit));
            let (read, written) = container::disk_bytes(&stats);
            samples.push(Sample::new(now, "container", &name, "disk_read_bytes", read));
            samples.push(Sample::new(now, "container", &name, "disk_write_bytes", written));
        }
        samples
    }

    /// What killed a container since the last look: the engine's `oom` and failed `die` events, logged and stored at their own time.
    async fn events(&self, now: i64) -> Vec<Sample> {
        let from = self.events_from.load(Ordering::SeqCst);
        let events = match self.docker.events(from / 1000, now / 1000).await {
            Ok(events) => events,
            Err(error) => {
                tracing::error!(error = %error, "sample.docker.events_failed");
                return Vec::new();
            }
        };
        self.events_from.store(now, Ordering::SeqCst);
        let mut samples = Vec::new();
        for event in events.iter().filter(|e| e.time_ms >= from - 1000) {
            match notable(event) {
                Some(Notable::OutOfMemory) => {
                    tracing::warn!(container = %event.container, "docker.oom");
                    samples.push(Sample::new(event.time_ms, "container", &event.container, "oom", 1.0));
                }
                Some(Notable::Died(code)) => {
                    tracing::warn!(container = %event.container, exit_code = code, "docker.died");
                    samples.push(Sample::new(event.time_ms, "container", &event.container, "died", code as f64));
                }
                None => {}
            }
        }
        samples
    }
}

impl Handler<SampleContainers> for SampleContainersHandler {
    async fn handle(&self, _: SampleContainers) -> Result<(), PortError> {
        let samples = self.samples(self.clock.now_ms()).await;
        record(self.store.as_ref(), self.publisher.as_ref(), samples).await
    }
}
