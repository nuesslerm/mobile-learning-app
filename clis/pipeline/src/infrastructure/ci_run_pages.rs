//! `wf ci db runs --out <dir> [--runs N]`: the dashboard's run pages (`ci_database::run_pages`), with the levels `wf ci resources` stored idle and saturated seconds
//! with, and each run's commit subject from this checkout, else from the CI host, else empty.
use crate::infrastructure::ci_resources;
use ci_host::Host;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use ci_database::run_pages::{CiRunLevels, CommitTitles};

pub const DEFAULT_RUNS: usize = 50;
const GIT_DEADLINE: Duration = Duration::from_secs(10);
const API_DEADLINE: Duration = Duration::from_secs(10);

/// Commit subjects, each looked up once; the API is dropped after a request that got no answer, so a dead network costs one deadline, not one per run.
struct Titles {
    seen: Mutex<HashMap<String, String>>,
    api: Mutex<Option<Host>>,
}

impl Titles {
    fn new() -> Titles {
        Titles { seen: Mutex::new(HashMap::new()), api: Mutex::new(Host::of_job().ok()) }
    }

    fn fetch_title(&self, sha: &str) -> Option<String> {
        let host = locked(&self.api).clone()?;
        host.commit_title(sha, API_DEADLINE).unwrap_or_else(|_| {
            locked(&self.api).take();
            None
        })
    }
}

impl CommitTitles for Titles {
    fn title_of(&self, sha: &str) -> String {
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return String::new();
        }
        if let Some(title) = locked(&self.seen).get(sha) {
            return title.clone();
        }
        let title = from_git(sha).or_else(|| self.fetch_title(sha)).unwrap_or_default();
        locked(&self.seen).insert(sha.to_string(), title.clone());
        title
    }
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn from_git(sha: &str) -> Option<String> {
    let mut git = Command::new("git");
    git.args(["log", "-1", "--format=%s", sha, "--"]).current_dir(wf_kit::root::repo_root()).stdin(Stdio::null()).stderr(Stdio::null());
    let out = waits::output(&mut git, GIT_DEADLINE).ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

const LEVELS: CiRunLevels = CiRunLevels { idle_cpu_pct: ci_resources::IDLE_CPU, saturated_cpu_pct: ci_resources::SATURATED_CPU, saturated_psi_pct: ci_resources::SATURATED_PSI, sample_s: ci_resources::SAMPLE_S };

/// Writes the pages of the newest `runs` runs of the database at `db` into `out`.
pub(crate) fn export(db: &Path, out: &Path, runs: usize) -> Result<Value, String> {
    let generated_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    ci_database::run_pages::export(db, out, runs, LEVELS, generated_at, Arc::new(Titles::new()))
}
