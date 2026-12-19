//! The ledger of what CI did, kept across runs: every Nx task with its input hash and what became of it (`CI_TASK`), and every job's time
//! (`CI_JOB`): a task's time under one hash is comparable run to run whatever the cache did.
//!
//! A hosted job keeps its tasks in its own database file and the report job sends them to the shared database (`wf ci db merge`); outside a job the only store is a JSON lines file
//! (`WF_CI_LEDGER_FILE`) for replaying a history offline.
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
    fn record_tasks(&self, rows: &[Observed]) -> Result<(), String>;
}

/// The JSON lines file `WF_CI_LEDGER_FILE` names, when set; outside a hosted job there is no other store.
pub fn open() -> Option<Box<dyn Ledger>> {
    crate::infrastructure::ci_comment::var("WF_CI_LEDGER_FILE").map(|path| Box::new(FileLedger { path: path.into() }) as Box<dyn Ledger>)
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
}
