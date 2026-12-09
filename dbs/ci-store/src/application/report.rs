//! The document of `wf ci db report`: the newest runs with their jobs and slowest steps, and the cache hit rate of each job, as one static file for the dashboard.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ports::StoreError;
use super::store::CiStore;
use crate::domain::records::{CiJobHitRate, CiRun};

pub const SCHEMA: i64 = 1;
/// Runs kept in the document, newest first.
pub const NEWEST_RUNS: usize = 100;
/// Steps kept per run, longest first.
pub const STEPS_PER_RUN: usize = 25;
/// Runs the per-job hit rate counts.
pub const HIT_RATE_RUNS: u64 = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportJob {
    pub job: String,
    pub secs: i64,
    /// `skipped` jobs and the sampler placeholders (`ts` 0) are kept so the dashboard can count what it hides.
    pub conclusion: Option<String>,
    pub ts: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportStep {
    pub job: String,
    pub step: String,
    pub secs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportRun {
    pub run: CiRun,
    pub sha: String,
    /// Epoch seconds of the run's newest job; 0 when no job row has a stamp.
    pub ts: i64,
    pub jobs: Vec<CiReportJob>,
    pub steps: Vec<CiReportStep>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiReportDocument {
    pub schema: i64,
    pub generated_at: i64,
    pub source: String,
    pub runs: Vec<CiReportRun>,
    pub job_hit_rates: Vec<CiJobHitRate>,
}

/// Reads the report of the store: the newest runs by their newest job stamp, then by run id.
pub async fn document(store: &dyn CiStore, generated_at: i64, source: &str) -> Result<CiReportDocument, StoreError> {
    let mut by_run = BTreeMap::<String, Vec<_>>::new();
    for job in store.jobs(None).await? {
        by_run.entry(job.run_id.clone()).or_default().push(job);
    }
    let mut runs = store.runs().await?;
    let stamp = |id: &str| by_run.get(id).and_then(|jobs| jobs.iter().map(|j| j.ts).max()).unwrap_or(0);
    runs.sort_by(|a, b| (stamp(&b.run_id), &b.run_id).cmp(&(stamp(&a.run_id), &a.run_id)));
    runs.truncate(NEWEST_RUNS);
    let mut out = Vec::with_capacity(runs.len());
    for run in runs {
        let jobs = by_run.remove(&run.run_id).unwrap_or_default();
        let mut steps: Vec<CiReportStep> = store.steps(&run.run_id).await?.into_iter()
            .filter_map(|s| Some(CiReportStep { job: s.job, step: s.step?, secs: s.duration_s.filter(|d| *d > 0.0)? }))
            .collect();
        steps.sort_by(|a, b| b.secs.total_cmp(&a.secs));
        steps.truncate(STEPS_PER_RUN);
        out.push(CiReportRun {
            ts: jobs.iter().map(|j| j.ts).max().unwrap_or(0),
            sha: jobs.iter().map(|j| j.sha.as_str()).find(|s| !s.is_empty()).unwrap_or_default().to_string(),
            jobs: jobs.into_iter().map(|j| CiReportJob { job: j.job, secs: j.secs, conclusion: j.conclusion, ts: j.ts }).collect(),
            steps,
            run,
        });
    }
    Ok(CiReportDocument { schema: SCHEMA, generated_at, source: source.to_string(), runs: out, job_hit_rates: store.job_hit_rates(HIT_RATE_RUNS).await? })
}
