//! The `tests` section of the report: per kind of test (flow, integration, e2e) the newest runs' counts, every recorded test with its time and outcome per
//! run, its newest failure and steps, and the lists a reader starts from (slowest, failing, newly failing, flaky). Each test and count names the CI job and
//! step that ran it through its unit, the key `CI_UNIT` and `CI_TEST` share.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::records::{CiTest, CiTestStep, CiTestTotal};
use super::report::CiReportRun;

/// Runs of a kind kept in the document, newest first.
pub const TEST_RUNS: usize = 12;
/// Tests of a kind kept: the failing and flaky ones, then the slowest.
pub const MAX_TESTS: usize = 200;
/// Length of each of the lists.
pub const LIST: usize = 15;
pub const FLAKES: usize = 20;
const MESSAGE_CHARS: usize = 600;
const STACK_LINES: usize = 5;

/// The kind of test a stage runs; the stages of no kind (typecheck and unit tests) are not in the section.
pub fn kind_of(stage: &str) -> Option<&'static str> {
    match stage {
        "flow-tests" => Some("flow"),
        "integration-tests" => Some("integration"),
        s if s.ends_with("-e2e-tests") => Some("e2e"),
        _ => None,
    }
}

pub const KINDS: [&str; 3] = ["flow", "integration", "e2e"];

/// Where a unit ran in one run: the CI job and step that hold it (as the step breakdown placed it) and its wall span.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestPlace {
    pub stage: String,
    pub unit: String,
    pub job: String,
    pub step_no: Option<i64>,
    pub step: Option<String>,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
}

/// The counts of one CI job's tests of a kind in one run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestJobCount {
    pub job: String,
    pub passed: i64,
    pub failed: i64,
    pub skipped: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestRunSummary {
    pub run_id: String,
    pub sha: String,
    pub ts: i64,
    pub passed: i64,
    pub failed: i64,
    pub skipped: i64,
    /// Wall milliseconds from the first unit's start to the last one's end; the tests' own sum when no unit was placed.
    pub ms: i64,
    /// `totals` when the test binaries' own counts were recorded (every test); `rows` when only the recorded tests (the slow and the failed) were counted.
    pub counted: String,
    pub jobs: Vec<CiTestJobCount>,
    pub places: Vec<CiTestPlace>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestFailure {
    pub run_id: String,
    pub message: String,
    pub location: Option<String>,
    pub stack: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestStepEntry {
    pub name: String,
    pub t0_ms: i64,
    pub ms: i64,
    pub outcome: String,
}

/// One test over the kept runs; `ms` and `outcomes` line up with the kind's `runs` (`p` passed, `f` failed, `-` no row in that run).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestEntry {
    /// `unit / suite / test`.
    pub key: String,
    pub stage: String,
    pub unit: String,
    pub suite: String,
    pub test: String,
    pub ms: Vec<Option<i64>>,
    pub outcomes: String,
    pub p50_ms: i64,
    /// The newest failure of the kept runs that recorded one.
    pub failure: Option<CiTestFailure>,
    /// The steps of the newest run that recorded them, with that run.
    pub steps_run: Option<String>,
    pub steps: Option<Vec<CiTestStepEntry>>,
}

/// A test that passed after it failed on the same commit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestFlake {
    pub key: String,
    pub sha: String,
    pub failed_run: String,
    pub passed_run: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestKindReport {
    pub kind: String,
    pub runs: Vec<CiTestRunSummary>,
    pub tests: Vec<CiTestEntry>,
    /// Keys of the slowest tests by p50.
    pub slowest: Vec<String>,
    /// Keys of the tests that failed in the newest run, and of those of them that did not fail in the run before.
    pub failing: Vec<String>,
    pub newly_failing: Vec<String>,
    pub flaky: Vec<CiTestFlake>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiTestsReport {
    pub kinds: Vec<CiTestKindReport>,
}

type Key = (String, String, String);

fn key_text(k: &Key) -> String {
    format!("{} / {} / {}", k.0, k.1, k.2)
}

/// The job and step that hold a unit in a run: the step whose breakdown lists it (the job the row names first), else the job the row names.
fn place(run: &CiReportRun, job: &str, stage: &str, unit: &str) -> CiTestPlace {
    let mut found: Vec<CiTestPlace> = Vec::new();
    for j in &run.jobs {
        for s in &j.steps {
            for c in s.children.iter().flatten().filter(|c| c.name == unit && c.stage == stage) {
                found.push(CiTestPlace { stage: stage.into(), unit: unit.into(), job: j.job.clone(), step_no: Some(s.step_no), step: Some(s.name.clone()), started_ms: Some(c.started_ms), ended_ms: Some(c.ended_ms) });
            }
        }
    }
    let exact = found.iter().position(|p| p.job == job).unwrap_or(0);
    if found.is_empty() {
        return CiTestPlace { stage: stage.into(), unit: unit.into(), job: job.into(), step_no: None, step: None, started_ms: None, ended_ms: None };
    }
    found.swap_remove(exact)
}

fn failure_of(t: &CiTest) -> Option<CiTestFailure> {
    let message = t.failure.as_deref().filter(|m| !m.trim().is_empty())?;
    let message: String = message.chars().take(MESSAGE_CHARS).collect();
    let stack = t.stack.as_deref().map(|s| s.lines().take(STACK_LINES).collect::<Vec<_>>().join("\n")).filter(|s| !s.is_empty());
    Some(CiTestFailure { run_id: t.run_id.clone(), message, location: t.location.clone(), stack })
}

fn median(mut values: Vec<i64>) -> i64 {
    values.sort_unstable();
    values.get(values.len().saturating_sub(1) / 2).copied().unwrap_or(0)
}

/// The section for runs given newest first (their steps' breakdowns attached), from the tests, steps and counts of those runs.
pub fn tests_report(runs: &[CiReportRun], tests: &[CiTest], steps: &[CiTestStep], totals: &[CiTestTotal]) -> CiTestsReport {
    CiTestsReport { kinds: KINDS.iter().map(|kind| kind_report(kind, runs, tests, steps, totals)).filter(|k| !k.runs.is_empty()).collect() }
}

fn kind_report(kind: &str, runs: &[CiReportRun], tests: &[CiTest], steps: &[CiTestStep], totals: &[CiTestTotal]) -> CiTestKindReport {
    let of_kind = |stage: &str| kind_of(stage) == Some(kind);
    let mut rows_by_run = BTreeMap::<&str, Vec<&CiTest>>::new();
    for t in tests.iter().filter(|t| of_kind(&t.stage)) {
        rows_by_run.entry(t.run_id.as_str()).or_default().push(t);
    }
    let mut totals_by_run = BTreeMap::<&str, Vec<&CiTestTotal>>::new();
    for t in totals.iter().filter(|t| of_kind(&t.stage)) {
        totals_by_run.entry(t.run_id.as_str()).or_default().push(t);
    }
    let all: Vec<&CiReportRun> = runs.iter().filter(|r| rows_by_run.contains_key(r.run.run_id.as_str()) || totals_by_run.contains_key(r.run.run_id.as_str())).collect();
    let kept = &all[..all.len().min(TEST_RUNS)];

    // per test, per run index into `all`: the row (a failed row wins over a passed one, else the longer)
    let mut by_key = BTreeMap::<Key, BTreeMap<usize, &CiTest>>::new();
    for (i, run) in all.iter().enumerate() {
        for t in rows_by_run.get(run.run.run_id.as_str()).into_iter().flatten() {
            let slot = by_key.entry((t.unit.clone(), t.suite.clone(), t.test.clone())).or_default().entry(i).or_insert(t);
            if (t.outcome == "failed") as u8 > (slot.outcome == "failed") as u8 || (t.outcome == slot.outcome && t.ms > slot.ms) {
                *slot = t;
            }
        }
    }

    let summaries: Vec<CiTestRunSummary> = kept.iter().map(|run| run_summary(run, rows_by_run.get(run.run.run_id.as_str()), totals_by_run.get(run.run.run_id.as_str()))).collect();

    let mut steps_by_key = BTreeMap::<(&str, Key), Vec<&CiTestStep>>::new();
    for s in steps.iter().filter(|s| of_kind(&s.stage)) {
        steps_by_key.entry((s.run_id.as_str(), (s.unit.clone(), s.suite.clone(), s.test.clone()))).or_default().push(s);
    }

    let failed_in = |k: &Key, i: usize| by_key.get(k).and_then(|m| m.get(&i)).is_some_and(|t| t.outcome == "failed");
    let failing: Vec<Key> = if kept.is_empty() { Vec::new() } else { by_key.keys().filter(|k| failed_in(k, 0)).cloned().collect() };
    let newly: Vec<Key> = failing.iter().filter(|k| !failed_in(k, 1)).cloned().collect();

    let mut flaky: Vec<(usize, CiTestFlake)> = Vec::new();
    for (k, per_run) in &by_key {
        // newest pass that follows a failure of the same commit
        let found = per_run.iter().filter(|(_, t)| t.outcome != "failed").find_map(|(&pi, _)| {
            per_run.iter().find(|(&fi, t)| fi > pi && t.outcome == "failed" && !all[fi].sha.is_empty() && all[fi].sha == all[pi].sha).map(|(&fi, _)| (pi, fi))
        });
        if let Some((pi, fi)) = found {
            flaky.push((pi, CiTestFlake { key: key_text(k), sha: all[pi].sha.clone(), failed_run: all[fi].run.run_id.clone(), passed_run: all[pi].run.run_id.clone() }));
        }
    }
    flaky.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.key.cmp(&b.1.key)));

    let mut entries: Vec<CiTestEntry> = by_key
        .iter()
        .filter(|(_, per_run)| per_run.keys().any(|&i| i < kept.len()))
        .map(|(k, per_run)| {
            let ms: Vec<Option<i64>> = (0..kept.len()).map(|i| per_run.get(&i).map(|t| t.ms)).collect();
            let outcomes: String = (0..kept.len()).map(|i| per_run.get(&i).map_or('-', |t| if t.outcome == "failed" { 'f' } else { 'p' })).collect();
            let failure = (0..kept.len()).filter_map(|i| per_run.get(&i)).filter(|t| t.outcome == "failed").find_map(|t| failure_of(t));
            let newest_steps = (0..kept.len()).find_map(|i| steps_by_key.get(&(kept[i].run.run_id.as_str(), k.clone())).map(|s| (kept[i].run.run_id.clone(), s)));
            let (steps_run, steps) = match newest_steps {
                Some((run, list)) => {
                    let mut list: Vec<&&CiTestStep> = list.iter().collect();
                    list.sort_by_key(|s| s.idx);
                    (Some(run), Some(list.into_iter().map(|s| CiTestStepEntry { name: s.name.clone(), t0_ms: s.t0_ms, ms: s.ms, outcome: s.outcome.clone() }).collect()))
                }
                None => (None, None),
            };
            let stage = per_run.values().next().map(|t| t.stage.clone()).unwrap_or_default();
            CiTestEntry { key: key_text(k), stage, unit: k.0.clone(), suite: k.1.clone(), test: k.2.clone(), p50_ms: median(ms.iter().flatten().copied().collect()), ms, outcomes, failure, steps_run, steps }
        })
        .collect();
    entries.sort_by(|a, b| b.p50_ms.cmp(&a.p50_ms).then_with(|| a.key.cmp(&b.key)));
    let slowest: Vec<String> = entries.iter().take(LIST).map(|e| e.key.clone()).collect();
    let flaky: Vec<CiTestFlake> = flaky.into_iter().take(FLAKES).map(|f| f.1).collect();
    if entries.len() > MAX_TESTS {
        let must = |e: &CiTestEntry| e.outcomes.contains('f') || flaky.iter().any(|f| f.key == e.key);
        let (mut keep, rest): (Vec<CiTestEntry>, Vec<CiTestEntry>) = entries.into_iter().partition(must);
        let room = MAX_TESTS.saturating_sub(keep.len());
        keep.extend(rest.into_iter().take(room));
        keep.sort_by(|a, b| b.p50_ms.cmp(&a.p50_ms).then_with(|| a.key.cmp(&b.key)));
        entries = keep;
    }
    CiTestKindReport {
        kind: kind.to_string(),
        runs: summaries,
        tests: entries,
        slowest,
        failing: failing.iter().take(LIST).map(key_text).collect(),
        newly_failing: newly.iter().take(LIST).map(key_text).collect(),
        flaky,
    }
}

fn run_summary(run: &CiReportRun, rows: Option<&Vec<&CiTest>>, totals: Option<&Vec<&CiTestTotal>>) -> CiTestRunSummary {
    let rows: &[&CiTest] = rows.map_or(&[], Vec::as_slice);
    let totals: &[&CiTestTotal] = totals.map_or(&[], Vec::as_slice);
    let mut places = BTreeMap::<(String, String), CiTestPlace>::new();
    for (job, stage, unit) in rows.iter().map(|t| (&t.job, &t.stage, &t.unit)).chain(totals.iter().map(|t| (&t.job, &t.stage, &t.unit))) {
        places.entry((stage.clone(), unit.clone())).or_insert_with(|| place(run, job, stage, unit));
    }
    let job_of = |stage: &str, unit: &str| places.get(&(stage.to_string(), unit.to_string())).map(|p| p.job.clone()).unwrap_or_default();
    let mut jobs = BTreeMap::<String, CiTestJobCount>::new();
    let mut count = |job: String, passed: i64, failed: i64, skipped: i64| {
        let c = jobs.entry(job.clone()).or_insert(CiTestJobCount { job, passed: 0, failed: 0, skipped: 0 });
        c.passed += passed;
        c.failed += failed;
        c.skipped += skipped;
    };
    let counted = if totals.is_empty() {
        for t in rows {
            let failed = (t.outcome == "failed") as i64;
            count(job_of(&t.stage, &t.unit), 1 - failed, failed, 0);
        }
        "rows"
    } else {
        for t in totals {
            count(job_of(&t.stage, &t.unit), t.passed, t.failed, t.skipped);
        }
        "totals"
    };
    let jobs: Vec<CiTestJobCount> = jobs.into_values().collect();
    let spans: Vec<(i64, i64)> = places.values().filter_map(|p| p.started_ms.zip(p.ended_ms)).collect();
    let ms = match (spans.iter().map(|s| s.0).min(), spans.iter().map(|s| s.1).max()) {
        (Some(a), Some(b)) => b - a,
        _ => rows.iter().map(|t| t.ms).sum(),
    };
    CiTestRunSummary {
        run_id: run.run.run_id.clone(),
        sha: run.sha.clone(),
        ts: run.ts,
        passed: jobs.iter().map(|j| j.passed).sum(),
        failed: jobs.iter().map(|j| j.failed).sum(),
        skipped: jobs.iter().map(|j| j.skipped).sum(),
        ms,
        counted: counted.to_string(),
        jobs,
        places: places.into_values().collect(),
    }
}
