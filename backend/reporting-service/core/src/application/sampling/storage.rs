//! What every container holds on disk.
use super::record;
use crate::application::ports::{Clock, DockerEngine, MetricsStore, PortError, SamplePublisher};
use crate::domain::sample::Sample;
use std::sync::Arc;
use use_case::{Handler, Message};

#[derive(Default)]
pub struct SampleStorage;

impl Message for SampleStorage {
    type Output = ();
    type Error = PortError;
}

pub struct SampleStorageHandler {
    pub docker: Arc<dyn DockerEngine>,
    pub clock: Arc<dyn Clock>,
    pub store: Arc<dyn MetricsStore>,
    pub publisher: Arc<dyn SamplePublisher>,
}

impl SampleStorageHandler {
    async fn samples(&self, now: i64) -> Vec<Sample> {
        let containers = match self.docker.system_df().await {
            Ok(containers) => containers,
            Err(error) => {
                tracing::error!(error = %error, "sample.storage.df_failed");
                return Vec::new();
            }
        };
        containers
            .iter()
            .filter_map(|container| {
                let name = container.display_name();
                (!name.is_empty()).then(|| {
                    [
                        Sample::new(now, "container", &name, "size_rw", container.size_rw.unwrap_or(0.0)),
                        Sample::new(now, "container", &name, "size_rootfs", container.size_root_fs.unwrap_or(0.0)),
                    ]
                })
            })
            .flatten()
            .collect()
    }
}

impl Handler<SampleStorage> for SampleStorageHandler {
    async fn handle(&self, _: SampleStorage) -> Result<(), PortError> {
        let samples = self.samples(self.clock.now_ms()).await;
        record(self.store.as_ref(), self.publisher.as_ref(), samples).await
    }
}
