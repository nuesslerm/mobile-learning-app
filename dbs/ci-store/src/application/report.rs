//! The document of `wf ci db report`: the newest runs with their jobs and every step, a per-step aggregate over them, and the cache hit rate of each job, as one static file for the dashboard.
use std::collections::BTreeMap;
use std::sync::Arc;

use super::ports::{CiStore, StoreError};
pub use crate::domain::breakdown::{CiChildAggregate, CiReportChild};
pub use crate::domain::compiler_report::{CiCompilerLeftover, CiCompilerPoint};
pub use crate::domain::report::{CiReportCommand, CiReportDocument, CiReportJob, CiReportPeriod, CiReportRun, CiReportStep, CiStepAggregate, CiStepPoint};
use crate::domain::breakdown::{attach_units, uncovered, LONG_STEP_S};
use crate::domain::compiler_report::compiler_points;
use crate::domain::report::{period, step_aggregates};
pub use crate::domain::tests_report::{CiTestEntry, CiTestFailure, CiTestFlake, CiTestJobCount, CiTestKindReport, CiTestPlace, CiTestRunSummary, CiTestStepEntry, CiTestsReport};
use crate::domain::tests_report::tests_report;
use crate::domain::traces::{traces_report, TRACE_RUNS};
pub use crate::domain::traces::{CiIoCalls, CiScreenFigures, CiTimingFigures, CiTracesReport, CiUseCaseFigures};
use use_case::{Handler, Message};

/// Schema 2 gained the optional breakdown fields (children, `longStepS`, `uncovered`) and `tests` without a bump: a reader of 2 without them still parses.
pub const SCHEMA: i64 = 2;
/// Runs kept in the document, newest first; with every step of 100 real runs the document was 3.9 MB, 70 keep it near 3 MB.
pub const NEWEST_RUNS: usize = 70;
/// The newest runs that keep their steps' commands; older runs drop them to keep the document small.
pub const COMMAND_RUNS: usize = 10;
/// Runs the per-job hit rate counts.
pub const HIT_RATE_RUNS: u64 = 40;

/// The newest runs by their newest job stamp, then by run id.
pub struct BuildCiReport {
    pub generated_at: i64,
    /// Where the rows came from, as the document names it.
    pub source: String,
}

impl Message for BuildCiReport {
    type Output = CiReportDocument;
    type Error = StoreError;
}

pub struct BuildCiReportHandler {
    store: Arc<dyn CiStore>,
}

impl BuildCiReportHandler {
    pub fn new(store: Arc<dyn CiStore>) -> Self {
        Self { store }
    }
}

impl Handler<BuildCiReport> for BuildCiReportHandler {
    async fn handle(&self, BuildCiReport { generated_at, source }: BuildCiReport) -> Result<CiReportDocument, StoreError> {
        let mut by_run = BTreeMap::<String, Vec<_>>::new();
        for job in self.store.jobs(None).await? {
            by_run.entry(job.run_id.clone()).or_default().push(job);
        }
        let mut runs = self.store.runs().await?;
        let stamp = |id: &str| by_run.get(id).and_then(|jobs| jobs.iter().map(|j| j.ts).max()).unwrap_or(0);
        runs.sort_by(|a, b| (stamp(&b.run_id), &b.run_id).cmp(&(stamp(&a.run_id), &a.run_id)));
        runs.truncate(NEWEST_RUNS);
        let mut out = Vec::with_capacity(runs.len());
        for (index, run) in runs.into_iter().enumerate() {
            let jobs = by_run.remove(&run.run_id).unwrap_or_default();
            let commands_kept = index < COMMAND_RUNS;
            let mut commands = BTreeMap::<(String, i64), Vec<CiReportCommand>>::new();
            if commands_kept {
                for c in self.store.commands(&run.run_id).await? {
                    commands.entry((c.job, c.step_no)).or_default().push(CiReportCommand { command: c.command, category: c.category, duration_ms: c.duration_ms, outcome: c.outcome });
                }
            }
            let mut steps = BTreeMap::<String, Vec<CiReportStep>>::new();
            for s in self.store.steps(&run.run_id).await? {
                steps.entry(s.job.clone()).or_default().push(CiReportStep {
                    commands: commands.remove(&(s.job, s.step_no)).unwrap_or_default(),
                    name: s.step.unwrap_or_default(),
                    step_no: s.step_no,
                    started: s.started,
                    completed: s.completed,
                    duration_s: s.duration_s,
                    conclusion: s.conclusion,
                    idle_s: s.idle_s,
                    saturated_s: s.saturated_s,
                    children: None,
                });
            }
            let mut report_jobs: Vec<CiReportJob> = jobs.iter().map(|j| CiReportJob { steps: steps.remove(&j.job).unwrap_or_default(), job: j.job.clone(), secs: j.secs, conclusion: j.conclusion.clone(), ts: j.ts }).collect();
            report_jobs.extend(steps.into_iter().map(|(job, steps)| CiReportJob { job, secs: 0, conclusion: None, ts: 0, steps }));
            out.push(CiReportRun {
                ts: jobs.iter().map(|j| j.ts).max().unwrap_or(0),
                sha: jobs.iter().map(|j| j.sha.as_str()).find(|s| !s.is_empty()).unwrap_or_default().to_string(),
                jobs: report_jobs,
                commands_kept,
                run,
            });
        }
        attach_units(&mut out, &self.store.units(None).await?);
        let ids: Vec<String> = out.iter().map(|r| r.run.run_id.clone()).collect();
        let tests = tests_report(&out, &self.store.tests_of(&ids).await?, &self.store.test_steps_of(&ids).await?, &self.store.test_totals_of(&ids).await?);
        let mut readings = Vec::new();
        for id in ids.iter().take(HIT_RATE_RUNS as usize) {
            readings.extend(self.store.metrics_of_run(id).await?);
        }
        let compiler = compiler_points(&readings);
        let (use_cases, screens) = self.store.newest_traces(TRACE_RUNS).await?;
        let aggregates = step_aggregates(&out);
        Ok(CiReportDocument {
            schema: SCHEMA,
            generated_at,
            source,
            period: period(&out),
            uncovered: Some(uncovered(&aggregates)),
            long_step_s: Some(LONG_STEP_S),
            step_aggregates: aggregates,
            runs: out,
            job_hit_rates: self.store.job_hit_rates(HIT_RATE_RUNS).await?,
            tests: Some(tests),
            compiler: if compiler.is_empty() { None } else { Some(compiler) },
            traces: traces_report(&use_cases, &screens),
        })
    }
}
