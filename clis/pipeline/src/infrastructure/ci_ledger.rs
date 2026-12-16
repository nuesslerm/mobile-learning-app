//! The ledger of what CI did, kept across runs: every Nx task with its input hash and what became of it (`CI_TASK`), and every job's time
//! (`CI_JOB`): a task's time under one hash is comparable run to run whatever the cache did.
//!
//! Two stores behind one port: the repo's sealed SQLite CI database (`wf_bucket::ci_db`, on the state ref), and a JSON lines file
//! (`WF_CI_LEDGER_FILE`) for replaying a history offline. The Autonomous Database behind ORDS that held it before is retired.
use serde_json::{json, Value};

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

pub trait Ledger {
    fn ensure(&self) -> Result<(), String>;
    fn record_tasks(&self, rows: &[Observed]) -> Result<(), String>;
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

}

// ---- file ----

pub struct FileLedger {
    pub path: std::path::PathBuf,
}

impl FileLedger {
    fn append(&self, lines: Vec<Value>) -> Result<(), String> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).map_err(|e| format!("{}: {e}", self.path.display()))?;
        lines.iter().try_for_each(|l| writeln!(file, "{l}")).map_err(|e| e.to_string())
    }

}

impl Ledger for FileLedger {
    fn ensure(&self) -> Result<(), String> {
        Ok(())
    }

    fn record_tasks(&self, rows: &[Observed]) -> Result<(), String> {
        self.append(rows.iter().map(|o| json!({ "t": "task", "run": o.run, "sha": o.sha, "ts": o.ts, "job": o.job, "task": o.task, "hash": o.hash, "outcome": o.outcome, "ms": o.ms, "passed": o.passed })).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(run: &str, task: &str, hash: &str, outcome: &str, ts: i64) -> Observed {
        Observed { run: run.into(), sha: format!("sha-{run}"), ts, job: "flow".into(), task: task.into(), hash: hash.into(), outcome: outcome.into(), ms: 1000, passed: true }
    }

    #[test]
    fn given_rows_when_stored_in_a_file_then_each_comes_back_as_one_json_line() {
        let dir = tempfile::tempdir().unwrap();
        let ledger = FileLedger { path: dir.path().join("l.jsonl") };
        ledger.record_tasks(&[row("1", "a:lint", "h1", "ran", 10), row("2", "a:lint", "h1", "hit", 20)]).unwrap();
        let kept = std::fs::read_to_string(&ledger.path).unwrap();
        assert_eq!(kept.lines().count(), 2);
        assert!(kept.contains("\"hash\":\"h1\"") && kept.contains("\"outcome\":\"hit\""), "{kept}");
    }

    #[test]
    fn given_rows_when_stored_in_the_sealed_database_then_the_database_holds_them() {
        let ledger = DbLedger::over(wf_bucket::ci_db::Working::from_sealed([3u8; 32], None).unwrap());
        ledger.record_tasks(&[row("1", "a:lint", "h1", "ran", 10), row("2", "a:lint", "h1", "hit", 20)]).unwrap();
        let stored = wf_bucket::ci_db::tasks_with_hashes(&ledger.work.path, &["h1".to_string()], "9").unwrap();
        assert_eq!(stored.len(), 2);
    }
}
