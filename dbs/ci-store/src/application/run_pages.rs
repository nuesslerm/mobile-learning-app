//! The dashboard's run pages: the rows of the newest runs, one page each and the index over them.
use std::collections::BTreeMap;

use super::ports::StoreError;
use super::store::CiStore;
use crate::domain::run_page::{index, page, RunRows};
pub use crate::domain::run_page::{
    CiPhase, CiRunCache, CiRunCounts, CiRunHead, CiRunIndex, CiRunJob, CiRunLevels, CiRunPage, CiRunPlan, CiRunReadings, CiRunReason, CiRunStep, CiRunTarget, BUILDS, TESTS,
};

/// The newest `want` runs with a finished job; `title_of` names a commit.
pub async fn run_pages(store: &dyn CiStore, want: usize, levels: CiRunLevels, generated_at: i64, title_of: &dyn Fn(&str) -> String) -> Result<(CiRunIndex, Vec<CiRunPage>), StoreError> {
    let mut latest = BTreeMap::<String, i64>::new();
    for job in store.jobs(None).await? {
        let at = latest.entry(job.run_id).or_default();
        *at = (*at).max(job.started.unwrap_or(job.ts));
    }
    let mut newest: Vec<(i64, String)> = latest.into_iter().map(|(run, at)| (at, run)).collect();
    newest.sort_by(|a, b| b.cmp(a));
    let runs = store.runs().await?;
    let mut pages = Vec::new();
    for (_, run_id) in newest {
        if pages.len() == want {
            break;
        }
        let of_run = store.runner_rows(&run_id).await?;
        let rows = RunRows {
            run: runs.iter().find(|r| r.run_id == run_id).cloned(),
            plan: store.plan(&run_id).await?,
            metrics: store.metrics_of_run(&run_id).await?,
            jobs: of_run.jobs,
            steps: of_run.steps,
            tasks: of_run.tasks,
            samples: of_run.samples,
            run_id,
        };
        let title = rows.jobs.iter().map(|j| j.sha.as_str()).find(|sha| !sha.is_empty()).map(title_of).unwrap_or_default();
        pages.extend(page(&rows, title, levels, generated_at));
    }
    let index = index(&mut pages, generated_at);
    Ok((index, pages))
}
