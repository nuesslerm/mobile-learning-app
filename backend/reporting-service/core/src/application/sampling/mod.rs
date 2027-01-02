//! The sweeps: each takes one kind of figure from the VM and records it.
mod containers;
mod host;
mod runner;
mod storage;

pub use containers::{SampleContainers, SampleContainersHandler};
pub use host::{SampleHost, SampleHostHandler};
pub use runner::{SampleRunner, SampleRunnerHandler};
pub use storage::{SampleStorage, SampleStorageHandler};

use crate::application::ports::{MetricsStore, PortError, SamplePublisher};
use crate::domain::sample::Sample;

/// Writes the samples to the store, then hands the same ones to the publisher whether or not the write succeeded.
async fn record(store: &dyn MetricsStore, publisher: &dyn SamplePublisher, samples: Vec<Sample>) -> Result<(), PortError> {
    if samples.is_empty() {
        return Ok(());
    }
    let stored = store.insert_samples(samples.clone()).await;
    publisher.publish(&samples).await;
    stored
}
