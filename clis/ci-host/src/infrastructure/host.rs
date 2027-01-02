//! The host's API. A run or a job is the host's JSON: `id`, `name`, `status`, `conclusion`, `created_at`, `started_at`, `completed_at`,
//! `steps`, `head_sha`, `head_branch`.
use super::job;
use cli_http::{Request, Response};
use serde_json::{json, Value};
use std::process::Command;
use std::time::Duration;

const API: &str = "https://api.github.com";
const SITE: &str = "https://github.com";
const BOT: &str = "github-actions[bot]";
const PAGE: usize = 100;
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct Host {
    token: String,
    repo: String,
    api: String,
    site: String,
}

/// Where a comment stands: a proposed change (its number) or a commit.
#[derive(Clone, Copy)]
pub enum Thread<'a> {
    Change(u64),
    Commit(&'a str),
}

impl Thread<'_> {
    fn list(&self) -> String {
        match self {
            Thread::Change(number) => format!("issues/{number}/comments"),
            Thread::Commit(sha) => format!("commits/{sha}/comments"),
        }
    }

    fn one(&self, id: u64) -> String {
        match self {
            Thread::Change(_) => format!("issues/comments/{id}"),
            Thread::Commit(_) => format!("comments/{id}"),
        }
    }
}

fn base(name: &str, default: &str) -> String {
    std::env::var(name).ok().filter(|value| !value.is_empty()).unwrap_or_else(|| default.to_string()).trim_end_matches('/').to_string()
}

impl Host {
    fn new(token: String, repo: String) -> Host {
        Host { token, repo, api: base("GITHUB_API_URL", API), site: base("GITHUB_SERVER_URL", SITE) }
    }

    /// The host as this job sees it.
    pub fn of_job() -> Result<Host, String> {
        Ok(Host::new(job::token().ok_or("GITHUB_TOKEN is not set")?, job::repository().ok_or("GITHUB_REPOSITORY is not set")?))
    }

    /// The host as this job sees it, else as the person signed in on this machine.
    pub fn signed_in() -> Result<Host, String> {
        let token = job::token().or_else(cli_token).ok_or("GITHUB_TOKEN is not set and `gh auth token` gave none")?;
        let repo = job::repository().or_else(origin_repo).ok_or("GITHUB_REPOSITORY is not set and the origin remote is not a GitHub repository")?;
        Ok(Host::new(token, repo))
    }

    /// What no text this host sends may hold.
    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn repo_url(&self) -> String {
        format!("{}/{}", self.site, self.repo)
    }

    pub fn run_url(&self, run: &str) -> String {
        format!("{}/actions/runs/{run}", self.repo_url())
    }

    fn send(&self, method: &str, path: &str, body: Option<&Value>, timeout: Duration) -> Result<Response, String> {
        let url = format!("{}{path}", self.api);
        let mut request = Request::new(method, &url)
            .header("Authorization", &format!("Bearer {}", self.token))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "wf-ci-host")
            .timeout(timeout)
            .follow_redirects();
        if let Some(body) = body {
            request = request.json(body);
        }
        self.note_call(method, path);
        request.send().map_err(|error| format!("{method} {url}: {error}"))
    }

    fn get(&self, path: &str, what: &str) -> Result<Value, String> {
        json_of(self.send("GET", path, None, TIMEOUT)?, what)
    }

    fn of_repo(&self, path: &str) -> String {
        format!("/repos/{}/{path}", self.repo)
    }

    /// Every row of a listing, up to `pages` pages; `field` names the rows of an answer that is an object.
    fn listed(&self, path: &str, field: Option<&str>, pages: usize, what: &str) -> Result<Vec<Value>, String> {
        let separator = if path.contains('?') { '&' } else { '?' };
        let mut rows = Vec::new();
        for page in 1..=pages {
            let answer = self.get(&format!("{path}{separator}per_page={PAGE}&page={page}"), what)?;
            let got = field.map_or(&answer, |field| &answer[field]).as_array().cloned().unwrap_or_default();
            let full = got.len() >= PAGE;
            rows.extend(got);
            if !full || answer["total_count"].as_u64().is_some_and(|total| rows.len() as u64 >= total) {
                break;
            }
        }
        Ok(rows)
    }

    /// One line per call in the job's own `WF_CI_API_LOG`: the wf command that made it, the method and the path without its numbers and query,
    /// so the job can say which command spends the hourly budget. Only the real host counts: tests run against stand-in servers.
    fn note_call(&self, method: &str, path: &str) {
        let Some(log) = std::env::var("WF_CI_API_LOG").ok().filter(|log| !log.is_empty() && self.api == API) else { return };
        let command: Vec<String> = std::env::args().skip(1).take_while(|word| !word.starts_with('-')).take(3).collect();
        let line = format!("wf {}\t{method}\t{}\n", command.join(" "), numberless(path));
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(log).and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes()));
    }

    pub fn run(&self, run: &str) -> Result<Value, String> {
        self.get(&self.of_repo(&format!("actions/runs/{run}")), "reading the run")
    }

    /// The runs of the repository in `status` (`in_progress` or `queued`), newest first, at most a page.
    pub fn runs_in(&self, status: &str) -> Result<Vec<Value>, String> {
        let found = self.get(&self.of_repo(&format!("actions/runs?status={status}&per_page={PAGE}")), "listing the active runs")?;
        Ok(found["workflow_runs"].as_array().cloned().unwrap_or_default())
    }

    /// The newest green run of the same workflow as `run` on `branch`.
    pub fn last_green(&self, run: &Value, branch: &str) -> Option<String> {
        let path = self.of_repo(&format!("actions/workflows/{}/runs?branch={branch}&status=success&per_page=1", run["workflow_id"]));
        self.get(&path, "listing the green runs").ok()?["workflow_runs"].get(0)?["id"].as_u64().map(|id| id.to_string())
    }

    /// The commit of the newest run of the same workflow on `branch` that finished before `run`; a cancelled run finished nothing.
    pub fn commit_before(&self, run: &str, branch: &str) -> Result<Option<String>, String> {
        let current = self.run(run)?;
        let path = self.of_repo(&format!("actions/workflows/{}/runs?branch={branch}&status=completed&per_page={PAGE}", current["workflow_id"]));
        let found = self.get(&path, "listing the finished runs")?;
        let finished = |run: &&Value| run["id"].as_u64() < current["id"].as_u64() && matches!(run["conclusion"].as_str(), Some("success" | "failure"));
        let newest = found["workflow_runs"].as_array().into_iter().flatten().filter(finished).max_by_key(|run| run["id"].as_u64());
        Ok(newest.and_then(|run| run["head_sha"].as_str()).map(str::to_string))
    }

    pub fn jobs(&self, run: &str) -> Result<Vec<Value>, String> {
        self.listed(&self.of_repo(&format!("actions/runs/{run}/jobs")), Some("jobs"), 10, "listing the jobs")
    }

    pub fn job_log(&self, job: &Value) -> Result<String, String> {
        let path = self.of_repo(&format!("actions/jobs/{}/logs", job["id"].as_u64().unwrap_or(0)));
        let answer = self.send("GET", &path, None, TIMEOUT)?;
        if answer.ok() { Ok(answer.text()) } else { Err(format!("HTTP {}", answer.status)) }
    }

    /// How many annotations the job's page shows; `None` when the host does not say.
    pub fn job_annotations(&self, job: &Value) -> Option<usize> {
        let path = self.of_repo(&format!("check-runs/{}/annotations", job["id"].as_u64().unwrap_or(0)));
        self.get(&path, "reading the annotations").ok()?.as_array().map(Vec::len)
    }

    /// The API calls left in this hour; `None` when the host does not say.
    pub fn calls_left(&self) -> Result<Option<i64>, String> {
        Ok(self.get("/rate_limit", "reading the rate limit")?["resources"]["core"]["remaining"].as_i64())
    }

    /// The open change of `branch`: its number and its head commit (absent when the host did not say).
    pub fn open_change(&self, branch: &str) -> Result<Option<(u64, Option<String>)>, String> {
        let owner = self.repo.split('/').next().unwrap_or_default();
        let found = self.get(&self.of_repo(&format!("pulls?head={owner}:{branch}&state=open&per_page=1")), "finding the pull request")?;
        Ok(found.get(0).and_then(|change| Some((change["number"].as_u64()?, change["head"]["sha"].as_str().map(str::to_string)))))
    }

    pub fn change_head(&self, change: u64) -> Result<String, String> {
        let found = self.get(&self.of_repo(&format!("pulls/{change}")), "reading the pull request")?;
        found["head"]["sha"].as_str().map(str::to_string).ok_or_else(|| "the pull request has no head sha".to_string())
    }

    /// The commits of a change that carry comments, newest first.
    pub fn commented_commits(&self, change: u64) -> Result<Vec<String>, String> {
        let commits = self.listed(&self.of_repo(&format!("pulls/{change}/commits")), None, 1, "listing the commits")?;
        let commented = |commit: &&Value| commit["commit"]["comment_count"].as_u64().unwrap_or(0) > 0;
        Ok(commits.iter().rev().take(50).filter(commented).filter_map(|commit| commit["sha"].as_str().map(str::to_string)).collect())
    }

    /// The first line of a commit's message. `Err` when the host gave no answer at all, `None` when it does not know the commit.
    pub fn commit_title(&self, sha: &str, timeout: Duration) -> Result<Option<String>, String> {
        let answer = self.send("GET", &self.of_repo(&format!("commits/{sha}")), None, timeout)?;
        let commit = json_of(answer, "reading the commit").unwrap_or(Value::Null);
        Ok(commit["commit"]["message"].as_str().and_then(|text| text.lines().next()).filter(|line| !line.is_empty()).map(str::to_string))
    }

    /// The comments CI itself wrote there, each with its `id` and `body`.
    pub fn own_comments(&self, at: Thread) -> Result<Vec<Value>, String> {
        let mut comments = self.listed(&self.of_repo(&at.list()), None, 10, "listing the comments")?;
        comments.retain(|comment| comment["user"]["login"] == BOT && comment["user"]["type"] == "Bot");
        Ok(comments)
    }

    /// The text of every review CI itself wrote on a change, and of its comments on lines.
    pub fn own_reviews(&self, change: u64) -> Result<Vec<String>, String> {
        let mut texts = Vec::new();
        for listing in ["reviews", "comments"] {
            let rows = self.listed(&self.of_repo(&format!("pulls/{change}/{listing}")), None, 30, "listing the reviews")?;
            texts.extend(rows.iter().filter(|row| row["user"]["login"] == BOT).filter_map(|row| row["body"].as_str().map(str::to_string)));
        }
        Ok(texts)
    }

    /// Writes one review of `commit` on a change, with comments on lines of its new side (path, line, text), and gives its page. `None` when the
    /// host says a line is not part of the change.
    pub fn review(&self, change: u64, commit: &str, body: &str, on_lines: &[(&str, u32, String)]) -> Result<Option<String>, String> {
        let comments: Vec<Value> = on_lines.iter().map(|(path, line, text)| json!({ "path": path, "line": line, "side": "RIGHT", "body": text })).collect();
        let review = json!({ "commit_id": commit, "event": "COMMENT", "body": body, "comments": comments });
        let answer = self.send("POST", &self.of_repo(&format!("pulls/{change}/reviews")), Some(&review), TIMEOUT)?;
        if answer.status == 422 && !comments.is_empty() {
            return Ok(None);
        }
        let posted = json_of(answer, "posting the review")?;
        Ok(Some(posted["html_url"].as_str().unwrap_or_default().to_string()))
    }

    pub fn comment(&self, at: Thread, body: &str) -> Result<Value, String> {
        let posted = json_of(self.send("POST", &self.of_repo(&at.list()), Some(&json!({ "body": body })), TIMEOUT)?, "posting the comment")?;
        Ok(posted["id"].clone())
    }

    pub fn edit_comment(&self, at: Thread, id: u64, body: &str) -> Result<(), String> {
        json_of(self.send("PATCH", &self.of_repo(&at.one(id)), Some(&json!({ "body": body })), TIMEOUT)?, "updating the comment").map(|_| ())
    }

    /// Deletes a comment; one that is already gone is fine.
    pub fn delete_comment(&self, at: Thread, id: u64) -> Result<(), String> {
        let answer = self.send("DELETE", &self.of_repo(&at.one(id)), None, TIMEOUT)?;
        if answer.ok() || answer.status == 404 { Ok(()) } else { Err(format!("DELETE {id}: HTTP {}", answer.status)) }
    }
}

fn json_of(answer: Response, what: &str) -> Result<Value, String> {
    let text = answer.text();
    if answer.ok() {
        return serde_json::from_str(&text).map_err(|error| format!("{what}: {error}"));
    }
    let message = serde_json::from_str::<Value>(&text).ok().and_then(|value| value["message"].as_str().map(str::to_string)).unwrap_or(text);
    Err(format!("{what}: HTTP {}: {}", answer.status, message.chars().take(200).collect::<String>()))
}

/// `/repos/o/r/actions/runs/123/jobs?page=2` reads `/repos/o/r/actions/runs/{n}/jobs`.
fn numberless(path: &str) -> String {
    let path = path.split('?').next().unwrap_or(path);
    path.split('/').map(|part| if !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) { "{n}" } else { part }).collect::<Vec<_>>().join("/")
}

fn cli_token() -> Option<String> {
    let out = waits::output(Command::new("gh").args(["auth", "token"]), waits::TOOL_DEADLINE).ok()?;
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !token.is_empty()).then_some(token)
}

fn origin_repo() -> Option<String> {
    let out = waits::output(Command::new("git").args(["remote", "get-url", "origin"]), waits::TOOL_DEADLINE).ok()?;
    repo_of(String::from_utf8_lossy(&out.stdout).trim())
}

/// `owner/name` of a remote on the host, in its SSH or HTTPS form.
fn repo_of(remote: &str) -> Option<String> {
    let path = remote.split_once("github.com")?.1.trim_start_matches([':', '/']).trim_end_matches('/').trim_end_matches(".git");
    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(owner), Some(name), None) if !owner.is_empty() && !name.is_empty() => Some(format!("{owner}/{name}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{numberless, repo_of};

    #[test]
    fn given_a_path_with_numbers_and_a_query_when_it_is_logged_then_only_its_shape_is_kept() {
        assert_eq!(numberless("/repos/o/r/actions/runs/123/jobs?per_page=100&page=2"), "/repos/o/r/actions/runs/{n}/jobs");
    }

    #[test]
    fn given_the_remote_of_a_checkout_when_the_repository_is_read_then_both_address_forms_give_owner_and_name() {
        for remote in ["git@github.com:acme/app.git", "https://github.com/acme/app", "https://token@github.com/acme/app.git/"] {
            assert_eq!(repo_of(remote).as_deref(), Some("acme/app"), "{remote}");
        }
        assert_eq!(repo_of("https://example.com/acme/app.git"), None);
    }
}
