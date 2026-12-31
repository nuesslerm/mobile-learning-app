use super::ports::{FrameQuery, PerfStore, StoreError};
use crate::domain::records::PerfRun;
use crate::domain::report::{assemble, main_baseline, JourneyReport};
use std::sync::Arc;
use use_case::{Handler, Message};

/// The run a report is compared to.
#[derive(Clone, Debug, PartialEq)]
pub enum BaselineChoice {
    /// The run before it, measured the same way.
    Previous,
    /// The newest earlier hosted (`ci`) run measured the same way.
    Main,
    Run(String),
}

/// Reports the runs it selects: the newest run of each journey on each platform unless a CI run is named.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildPerfReports {
    /// Only the runs of this CI run.
    pub ci_run: Option<String>,
    pub journey: Option<String>,
    pub platform: Option<String>,
    pub baseline: BaselineChoice,
    pub threshold_pct: f64,
    pub trend: usize,
}

fn matches(request: &BuildPerfReports, run: &PerfRun) -> bool {
    request.ci_run.as_deref().is_none_or(|id| run.ci_run_id == id)
}

impl Message for BuildPerfReports {
    type Output = Vec<JourneyReport>;
    type Error = StoreError;
}

pub struct BuildPerfReportsHandler {
    store: Arc<dyn PerfStore>,
}

impl BuildPerfReportsHandler {
    pub fn new(store: Arc<dyn PerfStore>) -> Self {
        Self { store }
    }
}

impl Handler<BuildPerfReports> for BuildPerfReportsHandler {
    async fn handle(&self, request: BuildPerfReports) -> Result<Vec<JourneyReport>, StoreError> {
        let mut keys = self.store.journeys().await?;
        keys.retain(|k| request.journey.as_ref().is_none_or(|j| *j == k.journey) && request.platform.as_ref().is_none_or(|p| *p == k.platform));
        let explicit = match &request.baseline {
            BaselineChoice::Run(id) => Some(self.store.report(id).await?.ok_or_else(|| StoreError::NotFound(format!("baseline run {id} is not in the database")))?),
            _ => None,
        };
        let mut reports = Vec::new();
        for key in keys {
            let recent = self.store.recent(&key.platform, &key.journey, 0).await?;
            let Some(newest) = recent.iter().find(|r| matches(&request, r)) else { continue };
            let Some(current) = self.store.report(&newest.id).await? else { continue };
            let baseline = match &request.baseline {
                BaselineChoice::Previous => self.store.baseline(&current.run).await?,
                BaselineChoice::Main => match main_baseline(&current.run, &recent) {
                    Some(found) => self.store.report(&found.id).await?,
                    None => None,
                },
                BaselineChoice::Run(_) => explicit.clone().filter(|b| b.run.platform == key.platform && b.run.journey == key.journey && b.run.id != current.run.id),
            };
            let query = FrameQuery { journey: Some(key.journey.clone()), platform: Some(key.platform.clone()), source: Some(current.run.source.clone()), ..FrameQuery::default() };
            let points = self.store.metric_trend(&query).await?;
            reports.push(assemble(&current, baseline.as_ref(), &points, request.threshold_pct, request.trend));
        }
        Ok(reports)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_request_for_one_ci_run_when_runs_are_matched_then_only_its_own_are_reported_and_without_one_every_run_is() {
        // Given a run of one CI run, and requests for that one, another one and any
        let run = PerfRun { id: "a".into(), ci_run_id: "7".into(), job: "j".into(), journey: "editor".into(), platform: "android".into(), device: "emu".into(), skin: None, app_sha: "sha".into(), boot_ms: None, outcome: "passed".into(), recorded_at: 1, journey_version: 1, source: "ci".into(), profile: "p".into(), build_id: None };
        let request = |ci_run: Option<&str>| BuildPerfReports { ci_run: ci_run.map(Into::into), journey: None, platform: None, baseline: BaselineChoice::Previous, threshold_pct: 10.0, trend: 5 };

        // When each is asked whether it reports the run
        let answers = [Some("7"), Some("8"), None].map(|ci_run| matches(&request(ci_run), &run));

        // Then the one for another CI run does not
        assert_eq!(answers, [true, false, true]);
    }
}
