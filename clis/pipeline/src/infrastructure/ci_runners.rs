//! `wf ci db runners --out <dir> [--runs N]`: the CI Observatory's Runners page files (`wf_bucket::runners_export`), with each group's target and ceiling as
//! `wf ci observatory` judges them, the levels `wf ci resources` stored idle and saturated seconds with, and each run's commit subject from this checkout,
//! else from the GitHub API (`GITHUB_TOKEN`), else empty.
use crate::infrastructure::ci_comment::Env;
use crate::infrastructure::{ci_observatory, ci_resources};
use cli_http::Request;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use wf_bucket::runners_page::{GroupLimit, Thresholds};

pub const DEFAULT_RUNS: usize = 20;
const GIT_DEADLINE: Duration = Duration::from_secs(10);
const API_DEADLINE: Duration = Duration::from_secs(10);

/// Commit subjects, each looked up once; the API is dropped after a request that got no answer, so a dead network costs one deadline, not one per run.
struct Titles {
    seen: RefCell<HashMap<String, String>>,
    api: RefCell<Option<Env>>,
}

impl Titles {
    fn new() -> Titles {
        Titles { seen: RefCell::new(HashMap::new()), api: RefCell::new(Env::lenient().ok()) }
    }

    fn of(&self, sha: &str) -> String {
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return String::new();
        }
        if let Some(title) = self.seen.borrow().get(sha) {
            return title.clone();
        }
        let title = from_git(sha).or_else(|| self.fetch_title(sha)).unwrap_or_default();
        self.seen.borrow_mut().insert(sha.to_string(), title.clone());
        title
    }

    fn fetch_title(&self, sha: &str) -> Option<String> {
        let env = self.api.borrow().clone()?;
        let url = format!("{}/repos/{}/commits/{sha}", env.api, env.repo);
        let request = Request::new("GET", &url)
            .header("Authorization", &format!("Bearer {}", env.token))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "ci-runners")
            .timeout(API_DEADLINE);
        let reply = match request.send() {
            Ok(reply) => reply,
            Err(_) => {
                self.api.borrow_mut().take();
                return None;
            }
        };
        let commit: Value = serde_json::from_str(&reply.text()).ok().filter(|_| reply.ok())?;
        commit["commit"]["message"].as_str().and_then(|m| m.lines().next()).map(str::to_string).filter(|s| !s.is_empty())
    }
}

fn from_git(sha: &str) -> Option<String> {
    let mut git = Command::new("git");
    git.args(["log", "-1", "--format=%s", sha, "--"]).current_dir(wf_kit::root::repo_root()).stdin(Stdio::null()).stderr(Stdio::null());
    let out = waits::output(&mut git, GIT_DEADLINE).ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

fn limit_of(group: &str) -> GroupLimit {
    let (target_s, ceiling_s) = ci_observatory::group_budget(group);
    GroupLimit { target_s, ceiling_s }
}

pub(crate) const THRESHOLDS: Thresholds = Thresholds { idle_cpu_pct: ci_resources::IDLE_CPU, saturated_cpu_pct: ci_resources::SATURATED_CPU, saturated_psi_pct: ci_resources::SATURATED_PSI, sample_s: ci_resources::SAMPLE_S };

/// Writes the newest `runs` sampled runs of the database at `db` into `out`.
pub(crate) fn export(db: &Path, out: &Path, runs: usize) -> Result<Value, String> {
    let titles = Titles::new();
    let generated_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let title_of = |sha: &str| titles.of(sha);
    let options = wf_bucket::runners_export::Options { runs, generated_at, thresholds: THRESHOLDS, limit_of: &limit_of, title_of: &title_of };
    wf_bucket::runners_export::export(db, out, &options)
}
