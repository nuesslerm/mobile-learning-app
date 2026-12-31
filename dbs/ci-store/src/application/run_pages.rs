//! The dashboard's run pages: the rows of the newest runs, one page each and the index over them.
use std::collections::BTreeMap;
use std::sync::Arc;

use super::ports::{CiStore, CommitTitles, StoreError};
use crate::domain::run_page::{index, page, RunRows};
pub use crate::domain::run_page::{
    CiPhase, CiRunCache, CiRunCounts, CiRunHead, CiRunIndex, CiRunJob, CiRunLevels, CiRunPage, CiRunPlan, CiRunReadings, CiRunReason, CiRunStep, CiRunTarget, BUILDS, TESTS,
};
use use_case::{Handler, Message};

/// The newest `want` runs with a finished job.
pub struct BuildRunPages {
    pub want: usize,
    pub levels: CiRunLevels,
    pub generated_at: i64,
}

impl Message for BuildRunPages {
    type Output = (CiRunIndex, Vec<CiRunPage>);
    type Error = StoreError;
}

pub struct BuildRunPagesHandler {
    store: Arc<dyn CiStore>,
    titles: Arc<dyn CommitTitles>,
}

impl BuildRunPagesHandler {
    pub fn new(store: Arc<dyn CiStore>, titles: Arc<dyn CommitTitles>) -> Self {
        Self { store, titles }
    }
}

impl Handler<BuildRunPages> for BuildRunPagesHandler {
    async fn handle(&self, BuildRunPages { want, levels, generated_at }: BuildRunPages) -> Result<(CiRunIndex, Vec<CiRunPage>), StoreError> {
        let mut latest = BTreeMap::<String, i64>::new();
        for job in self.store.jobs(None).await? {
            let at = latest.entry(job.run_id).or_default();
            *at = (*at).max(job.started.unwrap_or(job.ts));
        }
        let mut newest: Vec<(i64, String)> = latest.into_iter().map(|(run, at)| (at, run)).collect();
        newest.sort_by(|a, b| b.cmp(a));
        let runs = self.store.runs().await?;
        let mut pages = Vec::new();
        for (_, run_id) in newest {
            if pages.len() == want {
                break;
            }
            let of_run = self.store.runner_rows(&run_id).await?;
            let rows = RunRows {
                run: runs.iter().find(|r| r.run_id == run_id).cloned(),
                plan: self.store.plan(&run_id).await?,
                metrics: self.store.metrics_of_run(&run_id).await?,
                jobs: of_run.jobs,
                steps: of_run.steps,
                tasks: of_run.tasks,
                samples: of_run.samples,
                run_id,
            };
            let title = rows.jobs.iter().map(|j| j.sha.as_str()).find(|sha| !sha.is_empty()).map(|sha| self.titles.title_of(sha)).unwrap_or_default();
            pages.extend(page(&rows, title, levels, generated_at));
        }
        let index = index(&mut pages, generated_at);
        Ok((index, pages))
    }
}
