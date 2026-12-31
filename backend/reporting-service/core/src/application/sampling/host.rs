//! How busy the VM itself is: CPU, memory, load, pressure and disk.
use super::record;
use crate::application::ports::{Clock, Heartbeat, HostReaders, MetricsStore, PortError, SamplePublisher};
use crate::domain::host;
use crate::domain::sample::Sample;
use std::sync::Arc;
use std::time::Duration;
use use_case::{Handler, Message};

/// `/proc/stat` is read twice and the delta taken; read back to back it is a few jiffies over a near-zero window, so the second read waits.
const PROC_READ_GAP: Duration = Duration::from_millis(120);

#[derive(Default)]
pub struct SampleHost;

impl Message for SampleHost {
    type Output = ();
    type Error = PortError;
}

pub struct SampleHostHandler {
    pub readers: Arc<dyn HostReaders>,
    pub heartbeat: Arc<dyn Heartbeat>,
    pub clock: Arc<dyn Clock>,
    pub store: Arc<dyn MetricsStore>,
    pub publisher: Arc<dyn SamplePublisher>,
}

impl SampleHostHandler {
    async fn samples(&self, now: i64) -> Vec<Sample> {
        let mut samples = Vec::new();
        let cpu = async {
            let first = self.readers.read_stat().await?;
            waits::pace_async("the second /proc/stat read", PROC_READ_GAP).await;
            let second = self.readers.read_stat().await?;
            Ok::<_, PortError>((host::cpu_percent(&first, &second), host::cpu_steal_iowait(&first, &second), host::cpu_kernel(&first, &second)))
        };
        match cpu.await {
            Ok((value, (steal, iowait), kernel)) => {
                samples.push(Sample::new(now, "host", "host", "cpu", value));
                samples.push(Sample::new(now, "host", "host", "cpu_steal", steal));
                samples.push(Sample::new(now, "host", "host", "cpu_iowait", iowait));
                samples.push(Sample::new(now, "host", "host", "cpu_kernel", kernel));
            }
            Err(error) => tracing::error!(error = %error, "sample.host.stat_failed"),
        }
        match self.readers.read_meminfo().await {
            Ok(contents) => {
                let (used, total) = host::memory_usage(&contents);
                samples.push(Sample::new(now, "host", "host", "memory_used", used));
                samples.push(Sample::new(now, "host", "host", "memory_total", total));
                samples.push(Sample::new(now, "host", "host", "swap_used", host::swap_used(&contents)));
            }
            Err(error) => tracing::error!(error = %error, "sample.host.meminfo_failed"),
        }
        match self.readers.read_loadavg().await {
            Ok(contents) => {
                if let Some(load) = host::load1(&contents) {
                    samples.push(Sample::new(now, "host", "host", "load1", load));
                }
            }
            Err(error) => tracing::error!(error = %error, "sample.host.loadavg_failed"),
        }
        // A kernel without pressure stall information has no such files; the other figures still stand.
        for (resource, metric) in [("memory", "psi_memory"), ("io", "psi_io"), ("cpu", "psi_cpu")] {
            if let Some(value) = self.readers.read_pressure(resource).await.ok().and_then(|text| host::pressure_some_avg10(&text)) {
                samples.push(Sample::new(now, "host", "host", metric, value));
            }
        }
        match self.readers.root_fs_kb().await {
            Ok((total_kb, available_kb)) => {
                samples.push(Sample::new(now, "host", "host", "disk_used", (total_kb - available_kb) * 1024.0));
                samples.push(Sample::new(now, "host", "host", "disk_total", total_kb * 1024.0));
            }
            Err(error) => tracing::error!(error = %error, "sample.host.df_failed"),
        }
        // The history a stall leaves at the log sink, next to the stored series.
        let figure = |metric: &str| samples.iter().find(|s| s.metric == metric).map_or(-1.0, |s| s.value);
        tracing::info!(
            cpu = figure("cpu"),
            memory_used = figure("memory_used"),
            memory_total = figure("memory_total"),
            swap_used = figure("swap_used"),
            load1 = figure("load1"),
            psi_memory = figure("psi_memory"),
            psi_io = figure("psi_io"),
            psi_cpu = figure("psi_cpu"),
            "sample.host"
        );
        self.heartbeat.beat().await;
        samples
    }
}

impl Handler<SampleHost> for SampleHostHandler {
    async fn handle(&self, _: SampleHost) -> Result<(), PortError> {
        let samples = self.samples(self.clock.now_ms()).await;
        record(self.store.as_ref(), self.publisher.as_ref(), samples).await
    }
}
