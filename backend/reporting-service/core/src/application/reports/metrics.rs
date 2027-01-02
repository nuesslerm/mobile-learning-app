//! What the store knows about the VM.
use crate::application::ports::{Clock, MetricsStore, PortError};
use crate::domain::headroom::{self, HeadroomReport};
use crate::domain::sample::{Sample, SeriesPoint, SeriesQuery};
use crate::domain::window;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct CountSamples;

impl Message for CountSamples {
    type Output = u64;
    type Error = PortError;
}

pub struct CountSamplesHandler {
    pub store: Arc<dyn MetricsStore>,
}

impl Handler<CountSamples> for CountSamplesHandler {
    async fn handle(&self, _: CountSamples) -> Result<u64, PortError> {
        self.store.row_count().await
    }
}

/// The newest sample of every series.
pub struct CurrentSamples;

impl Message for CurrentSamples {
    type Output = Vec<Sample>;
    type Error = PortError;
}

pub struct CurrentSamplesHandler {
    pub store: Arc<dyn MetricsStore>,
}

impl Handler<CurrentSamples> for CurrentSamplesHandler {
    async fn handle(&self, _: CurrentSamples) -> Result<Vec<Sample>, PortError> {
        self.store.latest().await
    }
}

/// The points of the asked window, or of the default one.
pub struct MetricSeries {
    pub window: Option<String>,
    pub query: SeriesQuery,
}

pub struct SeriesWindow {
    pub window: String,
    pub points: Vec<SeriesPoint>,
}

#[derive(Debug, thiserror::Error)]
pub enum SeriesError {
    #[error("invalid window")]
    InvalidWindow { accepted: Vec<&'static str> },
    #[error(transparent)]
    Store(#[from] PortError),
}

impl Message for MetricSeries {
    type Output = SeriesWindow;
    type Error = SeriesError;
}

pub struct MetricSeriesHandler {
    pub store: Arc<dyn MetricsStore>,
    pub clock: Arc<dyn Clock>,
}

impl Handler<MetricSeries> for MetricSeriesHandler {
    async fn handle(&self, MetricSeries { window, query }: MetricSeries) -> Result<SeriesWindow, SeriesError> {
        let window = window.unwrap_or_else(|| window::DEFAULT_WINDOW.to_string());
        let Some(ms) = window::window_ms(&window) else { return Err(SeriesError::InvalidWindow { accepted: window::window_names() }) };
        let points = self.store.series_for(ms, self.clock.now_ms(), &query).await?;
        Ok(SeriesWindow { window, points })
    }
}

pub struct Headroom;

impl Message for Headroom {
    type Output = HeadroomReport;
    type Error = PortError;
}

pub struct HeadroomHandler {
    pub store: Arc<dyn MetricsStore>,
}

impl Handler<Headroom> for HeadroomHandler {
    async fn handle(&self, _: Headroom) -> Result<HeadroomReport, PortError> {
        Ok(headroom::compute(&self.store.latest().await?))
    }
}
