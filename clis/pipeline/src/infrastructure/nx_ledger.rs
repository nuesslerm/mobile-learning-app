//! What the build engine did with each target of one job: the target, its input hash, whether it ran or was replayed, and its milliseconds.
//! One `wf: nx ledger {...}` line carries them into the job log and the `CI_TASK` rows into the job's own database.
use crate::infrastructure::ci_units::{self, JobRows};
use crate::infrastructure::{ci_ledger, ci_tests};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;
use wf_bucket::ci_db::{TestRow, UnitSpan};

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRun {
    pub task: String,
    pub hash: String,
    /// `ran` when the target was executed, `hit` when an earlier pass was replayed.
    pub outcome: &'static str,
    pub ms: i64,
    pub passed: bool,
    pub started_ms: i64,
    pub ended_ms: i64,
}

/// A target whose dependency failed never started, so it has no row.
pub(crate) fn tasks_of(outcomes: &[wf_run::Outcome]) -> Vec<TaskRun> {
    outcomes
        .iter()
        .filter(|o| o.outcome != "skipped")
        .map(|o| TaskRun {
            task: o.id.clone(),
            hash: o.hash.clone(),
            outcome: if o.outcome == "ran" { "ran" } else { "hit" },
            ms: o.ms as i64,
            passed: o.passed,
            started_ms: o.started_ms as i64,
            ended_ms: o.ended_ms as i64,
        })
        .collect()
}

/// The target of a task id `<package>:<target>`: the package has no colon, the target may (`mla-tamagui:test:flow` runs `test:flow`).
pub(crate) fn target_of(task: &str) -> &str {
    task.split_once(':').map_or("", |(_, target)| target)
}

/// A task shorter than this is not a gauge of its own: the series would be hundreds and say nothing.
const TASK_GAUGE_MIN_MS: i64 = 2_000;

fn slow_tasks(tasks: &[TaskRun]) -> impl Iterator<Item = (&TaskRun, f64)> {
    tasks.iter().filter(|t| t.outcome == "ran" && t.ms >= TASK_GAUGE_MIN_MS).map(|t| (t, t.ms as f64 / 1000.0))
}

/// How many targets of each suite ran and how many were replayed.
fn by_suite<'a>(rows: &'a JobRows, tasks: &[TaskRun]) -> BTreeMap<&'a str, (usize, usize)> {
    let mut suites: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for task in tasks {
        let count = suites.entry(rows.suite_of(&task.task)).or_default();
        if task.outcome == "ran" { count.0 += 1 } else { count.1 += 1 }
    }
    suites
}

/// An event and gauges per suite: `ci.nx.tasks{stage,outcome}`, `ci.nx.replay_ratio{stage}` and `ci.nx.task_s{stage,task}` for each task that ran for 2 s or more.
fn report(rows: &JobRows, tasks: &[TaskRun], units: &[UnitSpan], tests: &[TestRow]) {
    use wf_bucket::ci_metrics::{event, Gauges, ALL};
    let mut gauges = Gauges::new();
    for (suite, (ran, hit)) in by_suite(rows, tasks) {
        let ratio = hit as f64 / (ran + hit) as f64;
        event("info", "nx.stage.summary", &[("stage", suite.to_string()), ("ran", ran.to_string()), ("replayed", hit.to_string()), ("replay_ratio", format!("{ratio:.2}"))]);
        gauges.set("ci.nx.tasks", suite, "ran", ran as f64).set("ci.nx.tasks", suite, "hit", hit as f64).set("ci.nx.replay_ratio", suite, ALL, ratio);
    }
    for (task, seconds) in slow_tasks(tasks) {
        gauges.set("ci.nx.task_s", rows.suite_of(&task.task), &task.task, seconds);
    }
    ci_units::gauges(&mut gauges, units);
    ci_tests::gauges(&mut gauges, tests);
    gauges.send();
}

/// Writes everything a job's run left: the ledger line, the tasks, the spans, the test rows and the gauges.
pub(crate) fn emit(rows: &JobRows, tasks: &[TaskRun], cpu_seconds: f64, tests: &[TestRow]) {
    let list: Vec<Value> = tasks.iter().map(|t| json!({ "task": t.task, "hash": t.hash, "outcome": t.outcome, "ms": t.ms, "passed": t.passed })).collect();
    eprintln!("wf: nx ledger {}", json!({ "tasks": list }));
    record(rows, tasks, cpu_seconds);
    let units = ci_units::spans(rows, tasks);
    ci_units::ended(rows, &units);
    report(rows, tasks, &units, tests);
}

/// Records the local gate's cache input history and reports a failed diagnosis.
pub fn why(since: SystemTime) {
    let Some(home) = std::env::var_os("HOME").filter(|_| wf_bucket::nx_why::enabled()) else { return };
    let tasks = wf_bucket::nx_why::run_tasks(Path::new(&home), since);
    if tasks.is_empty() {
        return;
    }
    let report = wf_bucket::nx_why::report(&crate::infrastructure::e2e_tests::repo(), &tasks, true);
    if report["ok"] != true {
        eprintln!("wf: nx why {report}");
    }
}

/// The share of `cpu_seconds` (the CPU the whole run used, which the engine never reports per task) that a task that ran gets: its share of the milliseconds
/// the ran tasks took. A replayed task used none.
fn cpu_share(tasks: &[TaskRun], task: &TaskRun, cpu_seconds: f64) -> f64 {
    let total: i64 = tasks.iter().filter(|t| t.outcome == "ran").map(|t| t.ms).sum();
    if task.outcome != "ran" || total <= 0 {
        return 0.0;
    }
    cpu_seconds * task.ms as f64 / total as f64
}

/// Writes the tasks to the ledger from the job itself, keyed like the rows the ledger merges later, so the ledger holds every run's tasks
/// whether or not GitHub keeps the job's log (it has not, since 31 Oct 00:19 UTC).
fn record(rows: &JobRows, tasks: &[TaskRun], cpu_seconds: f64) {
    let var = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let Some(sha) = var("GITHUB_SHA") else { return };
    let ts = wf_kit::time::now_ms() as i64;
    // where this job's cached results came from (set by `wf cache event nx restore`), so a miss can be told apart by workflow, job and what the restore held
    let restored = wf_bucket::nx_store::restored();
    let (stage_key, restored_key) = (var(wf_bucket::nx_store::STAGE_ENV), var(wf_bucket::nx_store::KEY_ENV));
    let (workflow, gh_job, attempt) = (var("GITHUB_WORKFLOW"), var("GITHUB_JOB"), var("GITHUB_RUN_ATTEMPT"));
    // A CI job writes to its own local database and the report job merges it and sends it to the shared database: a job holds no database credential.
    let local: Vec<wf_bucket::ci_db::LedgerTask> = tasks
        .iter()
        .map(|t| wf_bucket::ci_db::LedgerTask {
            run: rows.run.clone(),
            sha: sha.clone(),
            ts,
            job: rows.suite_of(&t.task).to_string(),
            task: t.task.clone(),
            hash: t.hash.clone(),
            outcome: t.outcome.to_string(),
            ms: t.ms,
            passed: t.passed,
            started_ms: t.started_ms,
            ended_ms: t.ended_ms,
            cpu_s: cpu_share(tasks, t, cpu_seconds),
            workflow: workflow.clone(),
            gh_job: gh_job.clone(),
            cache_stage: stage_key.clone(),
            attempt: attempt.clone(),
            restored_key: restored_key.clone(),
            dir_has_hash: restored.as_ref().and_then(|r| r.has_dir(&t.hash)),
            db_has_hash: restored.as_ref().and_then(|r| r.has_db(&t.hash)),
            shard: Some(rows.job.clone()),
        })
        .collect();
    match wf_bucket::ci_db::record_tasks_local(&local) {
        Ok(true) => return,
        Ok(false) => {}
        Err(reason) => {
            wf_kit::wf_err!("wf: nx ledger not recorded: {reason}");
            return;
        }
    }
    let observed: Vec<ci_ledger::Observed> = local.into_iter().map(|t| ci_ledger::Observed { run: t.run, sha: t.sha, ts, job: t.job, task: t.task, hash: t.hash, outcome: t.outcome, ms: t.ms, passed: t.passed }).collect();
    if let Some(Err(reason)) = ci_ledger::open().map(|ledger| ledger.record_tasks(&observed)) {
        wf_kit::wf_err!("wf: nx ledger not recorded: {reason}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(name: &str, outcome: &'static str, ms: i64) -> TaskRun {
        TaskRun { task: name.into(), hash: "1".into(), outcome, ms, passed: true, started_ms: 0, ended_ms: 0 }
    }

    #[test]
    fn given_a_job_that_used_cpu_when_the_seconds_are_shared_then_a_task_that_ran_gets_its_share_of_the_milliseconds_and_a_replay_none() {
        // Given two tasks that ran for 30 and 10 seconds and one that was replayed
        let tasks = [task("a:test", "ran", 30_000), task("b:test", "ran", 10_000), task("c:test", "hit", 5_000)];
        // When 80 CPU seconds are shared
        let shares: Vec<f64> = tasks.iter().map(|t| cpu_share(&tasks, t, 80.0)).collect();
        // Then each task that ran has its part
        assert_eq!(shares, [60.0, 20.0, 0.0]);
    }

    #[test]
    fn given_targets_that_ran_were_replayed_and_never_started_when_read_then_the_last_has_no_row() {
        // Given the engine's outcomes of three targets
        let outcomes: Vec<wf_run::Outcome> = serde_json::from_value(json!([
            {"id": "a:unit", "hash": "7", "outcome": "ran", "passed": false, "ms": 900, "startedMs": 1000, "endedMs": 1900},
            {"id": "b:unit", "hash": "8", "outcome": "replayed", "passed": true, "ms": 5},
            {"id": "c:unit", "hash": "9", "outcome": "skipped", "passed": false, "ms": 0},
        ])).unwrap();
        // When they are read
        let tasks = tasks_of(&outcomes);
        // Then the skipped one is left out
        assert_eq!(tasks.iter().map(|t| (t.task.as_str(), t.outcome, t.passed, t.ended_ms)).collect::<Vec<_>>(), [("a:unit", "ran", false, 1900), ("b:unit", "hit", true, 0)]);
    }

    #[test]
    fn given_ran_and_replayed_tasks_when_the_slow_ones_are_picked_then_only_a_task_that_ran_for_two_seconds_or_more_is_a_series_in_seconds() {
        // Given tasks on both sides of two seconds, one of them replayed
        let tasks = [task("a:cargo-flow", "ran", 41_500), task("b:cargo-flow", "ran", 1_999), task("c:cargo-flow", "hit", 90_000), task("d:test:flow", "ran", 2_000)];
        // When the slow ones are picked, then the two that ran that long are left
        assert_eq!(slow_tasks(&tasks).map(|(t, s)| (t.task.as_str(), s)).collect::<Vec<_>>(), [("a:cargo-flow", 41.5), ("d:test:flow", 2.0)]);
    }

    #[test]
    fn given_a_job_with_two_suites_and_a_build_when_counted_then_each_suite_has_its_own_count() {
        // Given a unit test, a flow test and the build both need
        let rows = JobRows::new("1", "tests 1/1", [("a:unit".into(), "unit".into()), ("a:flow".into(), "flow".into())]);
        // When the job ran one, replayed one and built
        let counted = by_suite(&rows, &[task("a:unit", "ran", 1), task("a:flow", "hit", 1), task("a:cargo-build", "ran", 1)]);
        // Then the build counts for itself
        assert_eq!(counted, BTreeMap::from([("unit", (1, 0)), ("flow", (0, 1)), (ci_units::BUILD, (1, 0))]));
    }

    #[test]
    fn given_a_task_id_when_its_target_is_read_then_a_target_with_a_colon_is_whole() {
        assert_eq!(target_of("mla-tamagui:test:flow"), "test:flow");
        assert_eq!(target_of("crate-wf:cargo-flow"), "cargo-flow");
        assert_eq!(target_of("noproject"), "");
    }
}
