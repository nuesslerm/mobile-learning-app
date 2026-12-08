use crate::domain::records::{CiCacheEvent, CiCommand, CiConcurrency, CiJob, CiRun, CiStep, CiTask, CiTest, CiUnit};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Backend(String),
}

/// Everything one CI run measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CiReport {
    pub run: Option<CiRun>,
    pub jobs: Vec<CiJob>,
    pub steps: Vec<CiStep>,
    pub commands: Vec<CiCommand>,
    pub tasks: Vec<CiTask>,
    pub cache_events: Vec<CiCacheEvent>,
    pub units: Vec<CiUnit>,
    pub tests: Vec<CiTest>,
    pub concurrency: Vec<CiConcurrency>,
}

impl CiReport {
    pub fn is_empty(&self) -> bool {
        self.run.is_none()
            && self.jobs.is_empty()
            && self.steps.is_empty()
            && self.commands.is_empty()
            && self.tasks.is_empty()
            && self.cache_events.is_empty()
            && self.units.is_empty()
            && self.tests.is_empty()
            && self.concurrency.is_empty()
    }
}

#[async_trait::async_trait]
pub trait CiWriter: Send + Sync {
    /// Stores the report; a row whose primary key is already stored keeps the first row.
    async fn write(&self, report: &CiReport) -> Result<(), StoreError>;
}

#[async_trait::async_trait]
pub trait CiReader: Send + Sync {
    /// Every row stored for one run id.
    async fn report(&self, run_id: &str) -> Result<CiReport, StoreError>;
    /// The newest runs, newest first (run ids grow with time).
    async fn recent_runs(&self, limit: u64) -> Result<Vec<CiRun>, StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_default_report_when_checked_then_it_is_empty() {
        assert!(CiReport::default().is_empty());
    }

    #[test]
    fn given_a_report_with_a_job_when_checked_then_it_is_not_empty() {
        let job = CiJob {
            run_id: "1".into(), job: "j".into(), sha: "s".into(), ts: 0, kind: "k".into(), secs: 1, queued: 0, conclusion: None, started: None, group_key: None, step: None, excerpt: None, queued_s: None,
            runner: None, workflow: None, cores: None, samples: None, cpu_avg: None, cpu_p95: None, cpu_max: None, iowait_avg: None, mem_avg_mb: None, mem_peak_mb: None, mem_total_mb: None,
            swap_peak_mb: None, load1_max: None, psi_cpu_max: None, psi_mem_max: None, psi_io_max: None, read_mb: None, write_mb: None, duration_s: None, idle_s: None, saturated_s: None,
        };
        assert!(!CiReport { jobs: vec![job], ..CiReport::default() }.is_empty());
    }
}
