//! The ledger of what CI did, kept across runs: every Nx task with its input hash and what became of it (`CI_TASK`), and every job's time
//! (`CI_JOB`). `wf ci audit` judges runs against it: a task that ran although the same hash was already produced is a miss that
//! should have been a hit, and a task's time under one hash is comparable run to run whatever the cache did.
//!
//! Two stores behind one port: the repo's sealed SQLite CI database (`wf_bucket::ci_db`, on the state ref), and a JSON lines file
//! (`WF_CI_LEDGER_FILE`) for replaying a history offline. The Autonomous Database behind ORDS that held it before is retired.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// One Nx task of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    pub run: String,
    pub sha: String,
    pub ts: i64,
    pub job: String,
    pub task: String,
    pub hash: String,
    /// `ran` or `hit`.
    pub outcome: String,
    pub ms: i64,
    pub passed: bool,
}

/// One job of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct JobRow {
    pub run: String,
    pub sha: String,
    pub ts: i64,
    /// `push` or `cold` (a forced run, where nothing is replayed).
    pub kind: String,
    pub job: String,
    pub secs: i64,
    pub queued: i64,
}

/// One job that queued in a concurrency group (`CI_JOB.GROUP_KEY`): when it started (epoch seconds, 0 when it never did), how long it ran and how it ended.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupJob {
    pub run: String,
    pub job: String,
    pub group_key: String,
    pub started: i64,
    pub secs: i64,
    pub conclusion: String,
}

/// The sha and the task hashes of one run.
pub type RunHashes = (String, BTreeMap<String, String>);

pub trait Ledger {
    fn ensure(&self) -> Result<(), String>;
    fn record_tasks(&self, rows: &[Observed]) -> Result<(), String>;
    fn record_jobs(&self, rows: &[JobRow]) -> Result<(), String>;
    /// Earlier runs' rows (not `run`'s) for these hashes.
    fn priors(&self, hashes: &[String], run: &str) -> Result<Vec<Observed>, String>;
    /// The tasks among `tasks` that were replayed from a cache at least once: proof that a task can be cached at all.
    fn ever_hit(&self, tasks: &[String]) -> Result<BTreeSet<String>, String>;
    /// The sha and the task hashes of the newest run before `run`.
    fn previous(&self, run: &str) -> Result<Option<RunHashes>, String>;
    /// Each job's seconds in the newest `runs` cold runs, newest first.
    fn cold_jobs(&self, runs: usize) -> Result<BTreeMap<String, Vec<i64>>, String>;
    /// The jobs with a concurrency group that were still running at or after `since` (epoch seconds): one that started before it and held the group into it counts.
    fn group_jobs(&self, since: i64) -> Result<Vec<GroupJob>, String>;
}

/// The store this environment names: a file when `WF_CI_LEDGER_FILE` is set, else the sealed CI database, which needs `CI_DB_KEY`.
pub fn open() -> Result<Box<dyn Ledger>, String> {
    if let Some(path) = crate::infrastructure::ci_comment::var("WF_CI_LEDGER_FILE") {
        return Ok(Box::new(FileLedger { path: path.into() }));
    }
    wf_bucket::ci_db::key()?;
    Ok(Box::new(DbLedger::fetch()?))
}

// ---- the sealed CI database ----

/// The ledger in the sealed CI database (`wf_bucket::ci_db`): read from a working copy, and pushed back after each write.
pub struct DbLedger {
    work: wf_bucket::ci_db::Working,
    publish: bool,
}

impl DbLedger {
    pub fn fetch() -> Result<DbLedger, String> {
        Ok(DbLedger { work: wf_bucket::ci_db::Working::fetch()?, publish: true })
    }

    /// Over a working copy that is never pushed (tests, a dry run).
    #[cfg(test)]
    pub fn over(work: wf_bucket::ci_db::Working) -> DbLedger {
        DbLedger { work, publish: false }
    }

}

impl Ledger for DbLedger {
    fn ensure(&self) -> Result<(), String> {
        wf_bucket::ci_db::ensure_ledger(&self.work.connect()?)
    }

    fn record_tasks(&self, rows: &[Observed]) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        let tasks: Vec<wf_bucket::ci_db::LedgerTask> = rows
            .iter()
            .map(|o| wf_bucket::ci_db::LedgerTask { run: o.run.clone(), sha: o.sha.clone(), ts: o.ts, job: o.job.clone(), task: o.task.clone(), hash: o.hash.clone(), outcome: o.outcome.clone(), ms: o.ms, passed: o.passed, ..Default::default() })
            .collect();
        wf_bucket::ci_db::record_tasks_at(&self.work.path, &tasks)?;
        if self.publish {
            self.work.publish(&format!("ci db: {} tasks", rows.len()))?;
        }
        Ok(())
    }

    fn record_jobs(&self, rows: &[JobRow]) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        let jobs: Vec<wf_bucket::ci_db::JobRow> = rows
            .iter()
            .map(|j| wf_bucket::ci_db::JobRow { run: j.run.clone(), sha: j.sha.clone(), ts: j.ts, kind: j.kind.clone(), job: j.job.clone(), secs: j.secs, queued: j.queued, conclusion: None, started: None, group_key: None, step: None, excerpt: None, queued_s: None, runner: None })
            .collect();
        wf_bucket::ci_db::record_jobs_at(&self.work.path, &jobs)?;
        if self.publish {
            self.work.publish(&format!("ci db: {} jobs", rows.len()))?;
        }
        Ok(())
    }

    fn priors(&self, hashes: &[String], run: &str) -> Result<Vec<Observed>, String> {
        self.ensure()?;
        Ok(wf_bucket::ci_db::tasks_with_hashes(&self.work.path, hashes, run)?.into_iter().map(observed).collect())
    }

    fn ever_hit(&self, tasks: &[String]) -> Result<BTreeSet<String>, String> {
        self.ensure()?;
        Ok(wf_bucket::ci_db::tasks_ever_replayed(&self.work.path, tasks)?.into_iter().collect())
    }

    fn previous(&self, run: &str) -> Result<Option<RunHashes>, String> {
        self.ensure()?;
        let rows = wf_bucket::ci_db::previous_run_tasks(&self.work.path, run)?;
        Ok(rows.first().map(|r| (r.sha.clone(), rows.iter().map(|r| (r.task.clone(), r.hash.clone())).collect())))
    }

    fn cold_jobs(&self, runs: usize) -> Result<BTreeMap<String, Vec<i64>>, String> {
        let rows = wf_bucket::ci_db::cold_jobs_at(&self.work.path, runs as u64)?;
        Ok(newest_runs(&rows, runs, |j| (j.run.clone(), j.ts, j.job.clone(), j.secs)))
    }

    fn group_jobs(&self, since: i64) -> Result<Vec<GroupJob>, String> {
        let rows = wf_bucket::ci_db::group_jobs_at(&self.work.path, since)?;
        Ok(rows.into_iter().filter_map(|j| Some(GroupJob { run: j.run, job: j.job, group_key: j.group_key?, started: j.started.unwrap_or(0), secs: j.secs, conclusion: j.conclusion.unwrap_or_default() })).collect())
    }
}

fn observed(t: wf_bucket::ci_db::LedgerTask) -> Observed {
    Observed { run: t.run, sha: t.sha, ts: t.ts, job: t.job, task: t.task, hash: t.hash, outcome: t.outcome, ms: t.ms, passed: t.passed }
}

fn int(v: &Value, key: &str) -> i64 {
    v[key].as_i64().or_else(|| v[key].as_f64().map(|f| f as i64)).unwrap_or(0)
}

fn text_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn group_job_of(r: &Value, run: &str, job: &str, key: &str, started: &str, secs: &str, conclusion: &str) -> GroupJob {
    GroupJob { run: text_of(r, run), job: text_of(r, job), group_key: text_of(r, key), started: int(r, started), secs: int(r, secs), conclusion: text_of(r, conclusion) }
}

// ---- file ----

pub struct FileLedger {
    pub path: std::path::PathBuf,
}

impl FileLedger {
    fn lines(&self) -> Vec<Value> {
        std::fs::read_to_string(&self.path).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    fn append(&self, lines: Vec<Value>) -> Result<(), String> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).map_err(|e| format!("{}: {e}", self.path.display()))?;
        lines.iter().try_for_each(|l| writeln!(file, "{l}")).map_err(|e| e.to_string())
    }

    fn tasks(&self) -> Vec<Observed> {
        self.lines().iter().filter(|l| l["t"] == "task").filter_map(observed_of).collect()
    }
}

fn observed_of(v: &Value) -> Option<Observed> {
    let s = |k: &str| v[k].as_str().map(str::to_string);
    Some(Observed { run: s("run")?, sha: s("sha")?, ts: v["ts"].as_i64()?, job: s("job")?, task: s("task")?, hash: s("hash")?, outcome: s("outcome")?, ms: v["ms"].as_i64()?, passed: v["passed"].as_bool()? })
}

impl Ledger for FileLedger {
    fn ensure(&self) -> Result<(), String> {
        Ok(())
    }

    fn record_tasks(&self, rows: &[Observed]) -> Result<(), String> {
        self.append(rows.iter().map(|o| json!({ "t": "task", "run": o.run, "sha": o.sha, "ts": o.ts, "job": o.job, "task": o.task, "hash": o.hash, "outcome": o.outcome, "ms": o.ms, "passed": o.passed })).collect())
    }

    fn record_jobs(&self, rows: &[JobRow]) -> Result<(), String> {
        self.append(rows.iter().map(|j| json!({ "t": "job", "run": j.run, "sha": j.sha, "ts": j.ts, "kind": j.kind, "job": j.job, "secs": j.secs, "queued": j.queued })).collect())
    }

    fn priors(&self, hashes: &[String], run: &str) -> Result<Vec<Observed>, String> {
        Ok(self.tasks().into_iter().filter(|o| o.run != run && hashes.contains(&o.hash)).collect())
    }

    fn ever_hit(&self, tasks: &[String]) -> Result<BTreeSet<String>, String> {
        Ok(self.tasks().into_iter().filter(|o| o.outcome == "hit" && tasks.contains(&o.task)).map(|o| o.task).collect())
    }

    fn previous(&self, run: &str) -> Result<Option<RunHashes>, String> {
        let rows: Vec<Observed> = self.tasks().into_iter().filter(|o| o.run != run).collect();
        let Some(newest) = rows.iter().map(|o| o.ts).max() else { return Ok(None) };
        let last: Vec<&Observed> = rows.iter().filter(|o| o.ts == newest).collect();
        Ok(Some((last[0].sha.clone(), last.iter().map(|o| (o.task.clone(), o.hash.clone())).collect())))
    }

    fn cold_jobs(&self, runs: usize) -> Result<BTreeMap<String, Vec<i64>>, String> {
        let jobs: Vec<Value> = self.lines().into_iter().filter(|l| l["t"] == "job" && l["kind"] == "cold").collect();
        Ok(newest_runs(&jobs, runs, |j| (j["run"].as_str().unwrap_or("").to_string(), j["ts"].as_i64().unwrap_or(0), j["job"].as_str().unwrap_or("").to_string(), j["secs"].as_i64().unwrap_or(0))))
    }

    fn group_jobs(&self, since: i64) -> Result<Vec<GroupJob>, String> {
        let keyed = |l: &Value| l["t"] == "job" && l["group_key"].is_string() && l["started"].as_i64().unwrap_or(0) > 0 && l["started"].as_i64().unwrap_or(0) + l["secs"].as_i64().unwrap_or(0) >= since;
        Ok(self.lines().iter().filter(|l| keyed(l)).map(|r| group_job_of(r, "run", "job", "group_key", "started", "secs", "conclusion")).collect())
    }
}

/// Per job, the seconds of the newest `runs` runs, newest first.
fn newest_runs<T>(rows: &[T], runs: usize, pick: impl Fn(&T) -> (String, i64, String, i64)) -> BTreeMap<String, Vec<i64>> {
    let picked: Vec<(String, i64, String, i64)> = rows.iter().map(pick).collect();
    let mut order: Vec<(i64, String)> = picked.iter().map(|(run, ts, _, _)| (*ts, run.clone())).collect();
    order.sort_unstable();
    order.dedup();
    let keep: BTreeSet<String> = order.into_iter().rev().take(runs).map(|(_, run)| run).collect();
    let mut out: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
    for (run, ts, job, secs) in picked.into_iter().filter(|(run, ..)| keep.contains(run)) {
        let _ = run;
        out.entry(job).or_default().push((ts, secs));
    }
    out.into_iter()
        .map(|(job, mut v)| {
            v.sort_unstable_by_key(|(ts, _)| std::cmp::Reverse(*ts));
            (job, v.into_iter().map(|(_, secs)| secs).collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(run: &str, task: &str, hash: &str, outcome: &str, ts: i64) -> Observed {
        Observed { run: run.into(), sha: format!("sha-{run}"), ts, job: "flow".into(), task: task.into(), hash: hash.into(), outcome: outcome.into(), ms: 1000, passed: true }
    }

    #[test]
    fn given_rows_when_stored_in_a_file_then_priors_previous_and_proven_cacheable_tasks_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = FileLedger { path: dir.path().join("l.jsonl") };
        ledger.record_tasks(&[row("1", "a:lint", "h1", "ran", 10), row("2", "a:lint", "h1", "hit", 20), row("2", "b:lint", "h2", "ran", 20)]).unwrap();
        assert_eq!(ledger.priors(&["h1".into()], "3").unwrap().len(), 2);
        assert_eq!(ledger.priors(&["h1".into()], "1").unwrap().len(), 1);
        assert_eq!(ledger.ever_hit(&["a:lint".into(), "b:lint".into()]).unwrap().into_iter().collect::<Vec<_>>(), ["a:lint"]);
        let (sha, hashes) = ledger.previous("3").unwrap().unwrap();
        assert_eq!((sha.as_str(), hashes.len()), ("sha-2", 2));
        assert!(ledger.previous("9").unwrap().is_some() && FileLedger { path: dir.path().join("none") }.previous("1").unwrap().is_none());
    }

    #[test]
    fn given_rows_when_stored_in_the_sealed_database_then_priors_previous_cacheable_tasks_and_cold_jobs_come_back_as_from_the_file() {
        // Given a ledger over an empty, never-pushed working copy of the CI database
        let ledger = DbLedger::over(wf_bucket::ci_db::Working::from_sealed([3u8; 32], None).unwrap());
        // When tasks (one recorded twice) and cold jobs are stored
        ledger.record_tasks(&[row("1", "a:lint", "h1", "ran", 10), row("2", "a:lint", "h1", "hit", 20), row("2", "b:lint", "h2", "ran", 20), row("2", "b:lint", "h2", "ran", 20)]).unwrap();
        let job = |run: &str, ts: i64, secs: i64| JobRow { run: run.into(), sha: "s".into(), ts, kind: "cold".into(), job: "flow".into(), secs, queued: 0 };
        ledger.record_jobs(&[job("1", 1, 100), job("2", 2, 200), job("3", 3, 300)]).unwrap();
        // Then the queries answer what the file ledger answers
        assert_eq!(ledger.priors(&["h1".into()], "3").unwrap().len(), 2);
        assert_eq!(ledger.priors(&["h1".into()], "1").unwrap().len(), 1);
        assert_eq!(ledger.ever_hit(&["a:lint".into(), "b:lint".into()]).unwrap().into_iter().collect::<Vec<_>>(), ["a:lint"]);
        let (sha, hashes) = ledger.previous("3").unwrap().unwrap();
        assert_eq!((sha.as_str(), hashes.len()), ("sha-2", 2));
        assert_eq!(ledger.cold_jobs(2).unwrap()["flow"], [300, 200]);
    }

    #[test]
    fn given_jobs_with_groups_in_the_sealed_database_when_asked_then_only_started_grouped_jobs_that_held_the_window_come_back() {
        // Given a working copy with a started grouped job, an ungrouped one, a grouped one that never started, one that ended before the window and one that began before it and ran into it
        let ledger = DbLedger::over(wf_bucket::ci_db::Working::from_sealed([4u8; 32], None).unwrap());
        let row = |run: &str, job: &str, group: Option<&str>, started: i64| wf_bucket::ci_db::JobRow {
            run: run.into(), sha: "s".into(), ts: 1, kind: "flow-tests".into(), job: job.into(), secs: 30, queued: 0, conclusion: Some("cancelled".into()), started: Some(started), group_key: group.map(str::to_string), step: None, excerpt: None, queued_s: None, runner: None,
        };
        let rows: Vec<_> = [("1", "a", Some("k"), 500), ("1", "b", None, 500), ("2", "c", Some("k"), 0), ("3", "d", Some("k"), 50), ("4", "e", Some("k"), 90)].into_iter().map(|(run, job, group, started)| row(run, job, group, started)).collect();
        wf_bucket::ci_db::record_jobs_at(&ledger.work.path, &rows).unwrap();

        // When the grouped jobs since 100 are asked for
        let found = ledger.group_jobs(100).unwrap();

        // Then only the two grouped jobs that held the window are returned with their numbers
        let mut found = found;
        found.sort_by(|a, b| a.run.cmp(&b.run));
        assert_eq!(found.iter().map(|j| (j.run.as_str(), j.started, j.secs, j.conclusion.as_str())).collect::<Vec<_>>(), [("1", 500, 30, "cancelled"), ("4", 90, 30, "cancelled")]);
    }

    #[test]
    fn given_cold_runs_when_asked_then_each_job_has_the_seconds_of_the_newest_runs_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = FileLedger { path: dir.path().join("l.jsonl") };
        let job = |run: &str, ts: i64, secs: i64| JobRow { run: run.into(), sha: "s".into(), ts, kind: "cold".into(), job: "flow".into(), secs, queued: 0 };
        ledger.record_jobs(&[job("1", 1, 100), job("2", 2, 200), job("3", 3, 300)]).unwrap();
        assert_eq!(ledger.cold_jobs(2).unwrap()["flow"], [300, 200]);
    }
}
