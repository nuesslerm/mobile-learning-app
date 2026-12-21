//! `wf ci comment`: the run's report, on every run, most important first: the verdict with the wall time, what failed and why (read from
//! each failed job's log), the counts, a table of the jobs with a time bar,
//! then the cache, crate and e2e details; posted on the open PR and in the job summary, and, when a job failed, on the pushed commit.
//! Each run (and runner) keeps its own comment.
use pipeline_reporting::html;
pub(crate) use pipeline_reporting::{cell, epoch_of};

use crate::ci_skeleton::{pending, Lasts, Wait, CACHE, CACHE_HEALTH, CACHE_PROBLEMS, CHART, FIXED_COST, IDLE, JOBS, RUNNERS, SLOWEST_STEPS, TODO, WHERE_TIME};
use cli_http::{Request, Response};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;
use wf_bucket::cache_runs;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { flags: &["dry-run"], positional: Positional::None, ..Spec::NONE };
const BODY_CAP: usize = 60_000;
const RESERVED: usize = 4_000;
const LINE_CAP: usize = 300;
const CAUSE_LINES: usize = 8;
const DETAIL_LINES: usize = 40;
const SKIPPED_NAMES: usize = 5;
const UNIT_ROWS: usize = 200;
const CAUSE: &str = r#"^##\[error\]|\bsccache: error\b|^wf: |returned HTTP \d{3}|\bexitCode"?\s*[=:]\s*"?[1-9]|^#\d+ ERROR|^ERROR: |^Error response from daemon|^test .* FAILED$|^test result: FAILED|^error(\[E\d+\])?: |^\w*Error: |^FAIL |\berror TS\d+|^NX .*\bfailed\b|^Failed tasks:$|"verdict"\s*:\s*"(fail|error)"|"ok"\s*:\s*false|panicked at|^--- script (stdout|stderr|output) ---$"#;

#[derive(Clone)]
pub(crate) struct Env {
    pub(crate) token: String,
    pub(crate) repo: String,
    pub(crate) run: String,
    pub(crate) sha: String,
    pub(crate) api: String,
    pub(crate) server: String,
    pub(crate) branch: String,
    pub(crate) runner: String,
    /// `WF_CI_LABEL`: names a second pipeline running next to the CI ("GitHub-hosted"): its own comment, its own title.
    pub(crate) label: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) results: Option<String>,
}

struct Failure {
    name: String,
    step: String,
    took: String,
    cause: Vec<String>,
    more: Vec<String>,
    url: String,
}

pub(crate) fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

impl Env {
    /// The environment of a verb that is not about one run (`wf ci prune`): the run and the sha may be missing.
    pub(crate) fn lenient() -> Result<Env, String> {
        let mut env = Env::read_with(|name| var(name).or_else(|| matches!(name, "GITHUB_RUN_ID" | "GITHUB_SHA").then(|| "0".to_string())))?;
        env.summary = None;
        Ok(env)
    }

    pub(crate) fn read() -> Result<Env, String> {
        Env::read_with(var)
    }

    fn read_with(var: impl Fn(&str) -> Option<String>) -> Result<Env, String> {
        let need = |name: &str| var(name).ok_or_else(|| format!("{name} is not set"));
        let base = |name: &str, default: &str| var(name).unwrap_or_else(|| default.to_string()).trim_end_matches('/').to_string();
        Ok(Env {
            token: need("GITHUB_TOKEN")?,
            repo: need("GITHUB_REPOSITORY")?,
            run: need("GITHUB_RUN_ID")?,
            sha: need("GITHUB_SHA")?,
            api: base("GITHUB_API_URL", "https://api.github.com"),
            server: base("GITHUB_SERVER_URL", "https://github.com"),
            branch: var("GITHUB_REF_NAME").unwrap_or_else(|| "unknown".to_string()),
            runner: var("RUNNER_NAME").unwrap_or_else(|| "unknown".to_string()),
            label: var("WF_CI_LABEL"),
            summary: var("GITHUB_STEP_SUMMARY"),
            results: var("WF_CI_RESULTS"),
        })
    }
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a valid pattern"))
}

pub(crate) fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

pub(crate) fn cut(line: &str, max: usize) -> String {
    if line.chars().count() <= max {
        return line.to_string();
    }
    format!("{}…", line.chars().take(max).collect::<String>())
}

pub(crate) fn redact(line: &str, token: &str) -> String {
    static PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        Vec::from([
            (r"\b(?:gh[pousr]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{16,})", "[REDACTED]"),
            (r"(?i)\b(bearer|basic|token)\s+[A-Za-z0-9._~+/=-]{20,}", "${1} [REDACTED]"),
            (r"/p/[A-Za-z0-9_-]{16,}/n/", "/p/[REDACTED]/n/"),
            (r"(?i)([?&](?:sig|signature|token|access_token|x-amz-signature|x-amz-credential|x-amz-security-token))=[^&\s)]+", "${1}=[REDACTED]"),
        ])
        .into_iter()
        .map(|(pattern, with)| (Regex::new(pattern).expect("a valid pattern"), with))
        .collect()
    });
    let mut out = if token.len() >= 8 { line.replace(token, "[REDACTED]") } else { line.to_string() };
    for (pattern, with) in patterns {
        out = pattern.replace_all(&out, *with).into_owned();
    }
    out
}

pub(crate) fn epoch(value: &Value) -> Option<i64> {
    epoch_of(value.as_str()?)
}

fn took(job: &Value) -> String {
    match (epoch(&job["started_at"]), epoch(&job["completed_at"])) {
        (Some(from), Some(to)) if to >= from => match to - from {
            s if s >= 3600 => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
            s if s >= 60 => format!("{}m {:02}s", s / 60, s % 60),
            s => format!("{s}s"),
        },
        _ => "-".to_string(),
    }
}

fn is_failed(job: &Value) -> bool {
    matches!(job["conclusion"].as_str(), Some("failure" | "timed_out"))
}

/// A job GitHub ended within this many seconds of its recorded start was replaced while pending by a newer job of its concurrency group (it records its start at the
/// moment of the replacement); the owner accepts that, a job cancelled after running longer was killed.
pub(crate) const REPLACED_SECS: i64 = 2;

pub(crate) fn is_replaced_while_pending(job: &Value) -> bool {
    job["conclusion"] == "cancelled" && match (epoch(&job["started_at"]), epoch(&job["completed_at"])) {
        (Some(from), Some(to)) => to - from <= REPLACED_SECS,
        _ => false,
    }
}

pub(crate) fn failed_step(job: &Value) -> String {
    let steps = job["steps"].as_array().map(Vec::as_slice).unwrap_or_default();
    let with = |conclusions: &[&str]| steps.iter().find(|s| s["conclusion"].as_str().is_some_and(|c| conclusions.contains(&c)));
    with(&["failure", "timed_out"]).or_else(|| with(&["cancelled"])).map_or_else(|| "-".to_string(), |s| text(s, "name"))
}

pub(crate) fn send(env: &Env, method: &str, url: &str, body: Option<&Value>) -> Result<Response, String> {
    let mut request = Request::new(method, url)
        .header("Authorization", &format!("Bearer {}", env.token))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "ci-comment")
        .timeout(Duration::from_secs(60))
        .follow_redirects();
    if let Some(body) = body {
        request = request.json(body);
    }
    note_api_call(method, url);
    request.send().map_err(|e| format!("{method} {url}: {e}"))
}

/// One line per GitHub API call in `WF_GITHUB_API_LOG` (the hosted job's own file): the wf command that made it, the method and the path with its
/// numbers and query dropped, so the job can say which command spends the installation's hourly budget.
fn note_api_call(method: &str, url: &str) {
    // only the real API: a job's flow tests run wf against stand-in servers with the same variable set
    let Some(log) = var("WF_GITHUB_API_LOG").filter(|_| url.starts_with("https://api.github.com/")) else { return };
    let command: Vec<String> = std::env::args().skip(1).take_while(|a| !a.starts_with('-')).take(3).collect();
    let line = format!("wf {}\t{method}\t{}\n", command.join(" "), api_path(url));
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(log).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

/// `https://api.github.com/repos/o/r/actions/runs/123/jobs?page=2` reads `/repos/o/r/actions/runs/{n}/jobs`.
pub(crate) fn api_path(url: &str) -> String {
    let path = url.split('?').next().unwrap_or(url);
    let path = path.find("://").map_or(path, |i| path[i + 3..].find('/').map_or("", |j| &path[i + 3 + j..]));
    path.split('/').map(|part| if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) { "{n}" } else { part }).collect::<Vec<_>>().join("/")
}

pub(crate) fn json_of(reply: Response, what: &str) -> Result<Value, String> {
    if !reply.ok() {
        let body = reply.text();
        let message = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["message"].as_str().map(str::to_string)).unwrap_or(body);
        return Err(format!("{what}: HTTP {}: {}", reply.status, cut(&message, 200)));
    }
    serde_json::from_str(&reply.text()).map_err(|e| format!("{what}: {e}"))
}

pub(crate) fn list_jobs(env: &Env) -> Result<Vec<Value>, String> {
    list_jobs_of(env, &env.run)
}

/// Whether a job belongs to the area a run of several areas reports for (`WF_CI_AREA`): its own `<area> / ...` jobs and the shared `ci / ...` ones.
fn in_area(job: &Value, area: Option<&str>) -> bool {
    let Some(area) = area else { return true };
    job["name"].as_str().is_some_and(|n| n.starts_with(&format!("{area} / ")) || n.starts_with("ci / "))
}

pub(crate) fn list_jobs_of(env: &Env, run: &str) -> Result<Vec<Value>, String> {
    let area = if run == env.run { var("WF_CI_AREA") } else { None };
    let mut jobs: Vec<Value> = Vec::new();
    for page in 1..=10 {
        let url = format!("{}/repos/{}/actions/runs/{run}/jobs?per_page=100&page={page}", env.api, env.repo);
        let body = json_of(send(env, "GET", &url, None)?, "listing the jobs")?;
        let got = body["jobs"].as_array().cloned().unwrap_or_default();
        let (empty, total) = (got.is_empty(), body["total_count"].as_u64().unwrap_or(0) as usize);
        jobs.extend(got.into_iter().filter(|job| in_area(job, area.as_deref())).map(|mut job| {
            // a matrix job that was skipped before it expanded keeps its template as its name
            let name = job["name"].as_str().map(|n| n.replace("${{ matrix.app }}", "services"));
            if let Some(name) = name {
                // a name that still holds its template never expanded: the job did not run, the part before the template is its stem, or the lane a whole-name expression falls back to
                let lane = wf_bucket::job_name::unexpanded(&name).map(str::to_string);
                let unexpanded = lane.is_some() || name.contains("${{");
                let name = match (lane, name.split_once("${{")) {
                    (Some(lane), _) => lane,
                    (None, Some((stem, _))) => stem.trim().to_string(),
                    (None, None) => name,
                };
                job["name"] = Value::String(wf_bucket::job_name::job_name(&name).to_string());
                job["unexpanded"] = Value::Bool(unexpanded);
            }
            job
        }));
        if empty || jobs.len() >= total {
            break;
        }
    }
    Ok(jobs)
}

/// A docker pull's per-layer progress: hundreds of lines a deploy log carries and none of them is the failure.
fn pull_progress(line: &str) -> bool {
    ["Pulling fs layer", "Already exists", "Download complete", "Pull complete", "Verifying Checksum", "Waiting"].iter().any(|p| line.ends_with(p))
        || line.contains(" Extracting ")
        || line.contains(" Downloading [")
}

/// The job's log lines without timestamp or colour, minus GitHub's echo of each `run:` script and the group markers.
pub(crate) fn log_lines(log: &str) -> Vec<String> {
    static STAMP: OnceLock<Regex> = OnceLock::new();
    static COLOUR: OnceLock<Regex> = OnceLock::new();
    let (stamp, colour) = (re(&STAMP, r"^\x{feff}?\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z ?"), re(&COLOUR, r"\x1b\[[0-9;?]*[ -/]*[@-~]"));
    let mut echo = false;
    let mut lines = Vec::new();
    for raw in log.split('\n') {
        let line = stamp.replace(&colour.replace_all(raw, ""), "").trim().to_string();
        if line.starts_with("##[group]Run ") {
            echo = true;
        } else if line.starts_with("##[endgroup]") {
            echo = false;
        } else if !echo && !line.is_empty() && !["##[group]", "##[command]", "##[debug]"].iter().any(|p| line.starts_with(p)) && !pull_progress(&line) {
            lines.push(line);
        }
    }
    lines
}

/// The cache and compile figures, the stage summary and the per-kind progress lines (`wf: flow-tests: unit in crate-a, crate-b`) `wf`
/// prints around every run: they match a marker and are no cause.
fn is_statistics(line: &str) -> bool {
    static STAGE_LINE: OnceLock<Regex> = OnceLock::new();
    [
        "wf: build cache ",
        "wf: storage guard ",
        "wf: nx cost ",
        "wf: nx ledger ",
        "wf: nx why ",
        "wf: sccache ",
        "wf: compile cache ",
        "{\"ok\":false,\"stage\":",
        "{\"schema\":",
    ]
    .iter()
    .any(|p| line.starts_with(p))
        || cache_runs::session_from_line(line).is_some()
        || (line.starts_with('{') && (line.contains("\"failed_steps\"") || line.contains("\"live\":{\"ok\":")))
        || re(&STAGE_LINE, r"^wf: [\w-]+: [\w-]+ in ").is_match(line)
}

/// A line without the label Nx puts before every line a task prints (`crate-wf-login: `, `@backend/reporting-service: `): the marker patterns
/// are written for the tools' own lines.
fn untagged(line: &str) -> &str {
    static TAG: OnceLock<Regex> = OnceLock::new();
    match re(&TAG, r"^(?:crate-[A-Za-z0-9_-]+|@[A-Za-z0-9_/-]+):\s*").find(line) {
        Some(tag) => &line[tag.end()..],
        None => line,
    }
}

/// The lines that carry the failure, as indexes: a marker line, plus the lines that belong to it (a panic's message, a failed
/// script's stderr, the tasks Nx lists).
fn causes(lines: &[String]) -> Vec<usize> {
    static MARKERS: OnceLock<Regex> = OnceLock::new();
    let markers = re(&MARKERS, CAUSE);
    let (mut hits, mut follow, mut listing) = (Vec::new(), 0usize, false);
    for (at, line) in lines.iter().enumerate() {
        let item = listing && line.starts_with("- ");
        listing = line == "Failed tasks:" || item;
        let bare = untagged(line);
        let own = (markers.is_match(bare) && !is_statistics(bare)).then(|| {
            if bare.contains("panicked at") {
                3
            } else if bare.starts_with("--- script") {
                4
            } else if bare.starts_with("error: process didn't exit") {
                3
            } else {
                0
            }
        });
        if own.is_none() && !item && follow == 0 {
            continue;
        }
        follow = own.unwrap_or_else(|| follow.saturating_sub(1));
        hits.push(at);
    }
    hits
}

fn tail<T>(mut items: Vec<T>, keep: usize) -> Vec<T> {
    let from = items.len().saturating_sub(keep);
    items.split_off(from)
}

/// A line of Nx's list of failed tasks, or its headline: they say which tasks failed, not why.
fn is_task_listing(line: &str) -> bool {
    let bare = untagged(line);
    bare.starts_with("- ") || bare == "Failed tasks:" || bare.starts_with("NX ")
}

/// What went wrong in a job log (the lines for the table) and up to 40 lines of context before it (for the details block). The lines
/// that say why come first, a line that twelve tasks printed once with its count, and Nx's list of failed tasks as one line after.
fn analyse(log: &str, token: &str) -> (Vec<String>, Vec<String>) {
    let lines = log_lines(log);
    let hits = causes(&lines);
    let end = hits.last().map_or(lines.len(), |last| last + 1);
    let (listing, specific): (Vec<usize>, Vec<usize>) = hits.iter().copied().filter(|&at| !lines[at].starts_with("##[error]Process completed with exit code")).partition(|&at| is_task_listing(&lines[at]));
    let shape = |at: usize| cut(&redact(untagged(lines[at].strip_prefix("##[error]").unwrap_or(&lines[at])), token), LINE_CAP);
    let mut shown: Vec<usize> = Vec::new();
    let mut texts: Vec<(String, usize)> = Vec::new();
    for &at in &specific {
        let text = shape(at);
        match texts.iter_mut().find(|(t, _)| *t == text) {
            Some((_, n)) => *n += 1,
            None => {
                texts.push((text, 1));
                shown.push(at);
            }
        }
    }
    let mut cause: Vec<String> = texts.iter().map(|(t, n)| if *n > 1 { format!("{t} (x{n})") } else { t.clone() }).collect();
    cause = tail(cause, CAUSE_LINES);
    let tasks: Vec<String> = listing.iter().map(|&at| untagged(&lines[at]).trim_start_matches("- ").to_string()).filter(|l| !l.starts_with("NX ") && l != "Failed tasks:").collect();
    if !tasks.is_empty() {
        cause.push(cut(&format!("Failed tasks: {}", tasks.join(", ")), LINE_CAP));
    }
    if cause.is_empty() {
        cause = (end.saturating_sub(CAUSE_LINES)..end).map(shape).collect();
    }
    let skip: HashSet<usize> = hits.iter().copied().collect();
    let more: Vec<usize> = (0..end).filter(|at| !skip.contains(at)).collect();
    (cause, tail(more, DETAIL_LINES).into_iter().map(shape).collect())
}

pub(crate) fn read_log(env: &Env, job: &Value) -> Result<String, String> {
    let url = format!("{}/repos/{}/actions/jobs/{}/logs", env.api, env.repo, job["id"].as_u64().unwrap_or(0));
    send(env, "GET", &url, None).and_then(|r| if r.ok() { Ok(r.text()) } else { Err(format!("HTTP {}", r.status)) })
}

fn humanize_cause_line(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || is_statistics(trimmed) {
        return None;
    }
    if trimmed.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            if let Some(err) = v["error"].as_str().filter(|s| !s.is_empty()) {
                let next = v["next"].as_str().filter(|s| !s.is_empty());
                return Some(match next {
                    Some(n) => format!("{err} (next: {n})"),
                    None => err.to_string(),
                });
            }
        }
        return None;
    }
    Some(trimmed.to_string())
}

pub(crate) fn excerpt_of_log(token: &str, job: &Value, log: &str) -> (String, String) {
    let step = failed_step(job);
    let job_name = text(job, "name");
    let raw_causes = analyse(log, token).0;
    let echo = (!job_name.is_empty() && !step.is_empty()).then(|| format!("{job_name}: {step}"));
    let mut cleaned: Vec<String> = raw_causes
        .iter()
        .filter_map(|line| humanize_cause_line(line))
        .filter(|line| echo.as_deref() != Some(line.as_str()))
        .collect();
    if cleaned.is_empty() {
        cleaned = raw_causes;
    }
    (step, cleaned.join("\n").chars().take(700).collect())
}

/// The failed step of a finished job and the lines of its log that say why, as one short text for the CI database (`CI_JOB.EXCERPT`): the same causes the run
/// comment shows, joined, at most 700 characters. Empty when the log cannot be read.
pub(crate) fn excerpt_of(env: &Env, job: &Value) -> (String, String) {
    let step = failed_step(job);
    match read_log(env, job) {
        Ok(log) => excerpt_of_log(&env.token, job, &log),
        Err(_) => (step, String::new()),
    }
}

fn failure(env: &Env, job: &Value, log: &Result<String, String>) -> Failure {
    let (cause, more) = match log {
        Ok(log) => analyse(log, &env.token),
        Err(reason) => (vec![format!("the job log could not be read: {reason}")], Vec::new()),
    };
    Failure { name: text(job, "name"), step: failed_step(job), took: took(job), cause, more, url: text(job, "html_url") }
}

fn details(f: &Failure) -> String {
    let lines = f.more.iter().map(|l| l.replace("```", "'''")).collect::<Vec<_>>().join("\n");
    let link = if f.url.is_empty() { String::new() } else { format!("[Open the job]({})\n\n", f.url) };
    format!("\n<details><summary>{}: {} more log lines</summary>\n\n{link}```text\n{lines}\n```\n\n</details>\n", html(&f.name), f.more.len())
}

/// First line of the pull request comment: the one comment of a run, edited as its jobs go and left as its report. A later run removes it.
pub(crate) const LIVE_PREFIX: &str = "<!-- ci-live";

/// The part of the marker that tells a pipeline's comments from another's: empty for the CI itself, `:github-hosted` for one labelled so.
pub(crate) fn flavor(env: &Env) -> String {
    env.label.as_deref().map_or(String::new(), flavor_of)
}

pub(crate) fn flavor_of(label: &str) -> String {
    format!(":{}", label.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().trim_matches('-'))
}

pub(crate) fn live_marker(env: &Env) -> String {
    format!("{LIVE_PREFIX}{} run:{} -->", flavor(env), env.run)
}

fn marker(env: &Env) -> String {
    format!("<!-- ci-comment run:{} runner:{} -->", env.run, env.runner)
}

/// What one job's log says about the cache and the time: the build cache's stats lines summed, Nx's replay counts, the crates'
/// `cargo-flow` and `cargo-e2e` tasks, docker's cached layers and the EAS export, upload and served seconds.
#[derive(Default)]
struct Stats {
    cache: Option<Cache>,
    nx: Option<(u64, u64)>,
    crates: Vec<(String, bool)>,
    layers: Option<(u64, u64)>,
    eas: Option<String>,
    compiler: Option<String>,
}

#[derive(Default, Clone, Copy)]
struct Cache {
    hits: u64,
    misses: u64,
    puts: u64,
    quota: u64,
    gets: u64,
    get_ms: f64,
    get_max: f64,
    put_calls: u64,
    put_ms: f64,
    put_max: f64,
}

fn cache_of(lines: &[String]) -> Option<Cache> {
    let mut sum: Option<Cache> = None;
    for v in lines.iter().filter_map(|line| cache_runs::stats_from_line(line)) {
        let c = sum.get_or_insert_with(Cache::default);
        let (n, l) = (|key: &str| v[key].as_u64().unwrap_or(0), &v["latencyMs"]);
        (c.hits, c.misses, c.puts, c.quota) = (c.hits + n("hits"), c.misses + n("misses"), c.puts + n("puts"), c.quota + n("quotaExceeded"));
        c.gets += l["get"]["n"].as_u64().unwrap_or(0);
        c.get_ms += l["get"]["sumMs"].as_f64().unwrap_or(0.0);
        c.get_max = c.get_max.max(l["get"]["maxMs"].as_f64().unwrap_or(0.0));
        c.put_calls += l["put"]["n"].as_u64().unwrap_or(0);
        c.put_ms += l["put"]["sumMs"].as_f64().unwrap_or(0.0);
        c.put_max = c.put_max.max(l["put"]["maxMs"].as_f64().unwrap_or(0.0));
    }
    sum
}

fn stats(log: &str) -> Stats {
    static REPLAYED: OnceLock<Regex> = OnceLock::new();
    static CRATE: OnceLock<Regex> = OnceLock::new();
    static CACHED: OnceLock<Regex> = OnceLock::new();
    static BUILT: OnceLock<Regex> = OnceLock::new();
    static EAS: OnceLock<Regex> = OnceLock::new();
    let lines = log_lines(log);
    let (replayed, krate) = (re(&REPLAYED, r"(\d+) of (\d+) tasks replayed from the cache"), re(&CRATE, r"nx run (crate-[A-Za-z0-9_-]+):cargo-(?:flow|e2e)\s*(\[[^\]]*\])?"));
    let (cached, built) = (re(&CACHED, r"^#\d+ CACHED$"), re(&BUILT, r"^#\d+ DONE "));
    let eas = re(&EAS, r#""(exportS|uploadS|servedS)"\s*:\s*([0-9.]+)"#);
    let mut out = Stats { cache: cache_of(&lines), ..Stats::default() };
    let (mut nx, mut layers, mut times) = ((0u64, 0u64, false), (0u64, 0u64), Vec::<(String, String)>::new());
    let mut nx_stages: Option<(u64, u64)> = None;
    for line in &lines {
        if let Some(c) = replayed.captures(line) {
            nx = (nx.0 + c[1].parse::<u64>().unwrap_or(0), nx.1 + c[2].parse::<u64>().unwrap_or(0), true);
        }
        if line.contains("source=ci-cache msg=\"nx.stage.summary\"") {
            let fields = crate::infrastructure::ci_cache_health::fields(line);
            let count = |key| crate::infrastructure::ci_cache_health::get(&fields, key).parse::<u64>();
            if let (Ok(ran), Ok(replayed)) = (count("ran"), count("replayed")) {
                let totals = nx_stages.get_or_insert((0, 0));
                totals.0 += replayed;
                totals.1 += ran + replayed;
            }
        }
        if line.contains("source=ci-cache msg=\"compiler.output\"") {
            let fields = crate::infrastructure::ci_cache_health::fields(line);
            let get = |key| crate::infrastructure::ci_cache_health::get(&fields, key).to_string();
            out.compiler = Some(format!(
                "Tamagui compiler ({}): {} + {} stacks left to the runtime, {} hoisted styles, {} theme-bound views, {} bytes of iOS JS",
                get("skin"), get("runtime_xstack"), get("runtime_ystack"), get("hoisted_styles"), get("stable_style_views"), get("bundle_bytes")
            ));
        }
        if let Some(c) = krate.captures(line) {
            let (name, hit) = (c[1].to_string(), c.get(2).is_some_and(|m| m.as_str().contains("cache")));
            out.crates.retain(|(n, _)| *n != name);
            out.crates.push((name, hit));
        }
        if cached.is_match(line) {
            layers.0 += 1;
            layers.1 += 1;
        } else if built.is_match(line) {
            layers.1 += 1;
        }
        for c in eas.captures_iter(line) {
            times.retain(|(k, _)| *k != c[1]);
            times.push((c[1].to_string(), c[2].to_string()));
        }
    }
    out.nx = nx_stages.or_else(|| nx.2.then_some((nx.0, nx.1)));
    out.layers = (layers.1 > 0).then_some(layers);
    let find = |key: &str| times.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    out.eas = (!times.is_empty()).then(|| format!("EAS export {} s, upload {} s, served {} s", find("exportS").unwrap_or("-".into()), find("uploadS").unwrap_or("-".into()), find("servedS").unwrap_or("-".into())));
    out
}

fn mean(sum: f64, n: u64) -> String {
    if n == 0 { "-".to_string() } else { format!("{:.0} ms", sum / n as f64) }
}

fn seconds(span: i64) -> String {
    match span {
        s if s >= 3600 => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
        s if s >= 60 => format!("{}m {:02}s", s / 60, s % 60),
        s => format!("{s}s"),
    }
}

/// The longest step of a job that is the job's own work (not its setup or post steps) and its seconds.
pub(crate) fn slowest_of(job: &Value) -> Option<(String, i64)> {
    let steps = job["steps"].as_array()?;
    let span = |s: &Value| Some(epoch(&s["completed_at"])? - epoch(&s["started_at"])?);
    let (step, span) = steps.iter().filter(|s| !text(s, "name").starts_with("Post ") && !text(s, "name").starts_with("Set up")).filter_map(|s| Some((s, span(s)?))).max_by_key(|(_, span)| *span)?;
    Some((text(step, "name"), span))
}

fn slowest_step(job: &Value) -> Option<String> {
    slowest_of(job).filter(|(_, span)| *span >= 30).map(|(name, span)| format!("slowest step: {name} {}", seconds(span)))
}

pub(crate) fn span_secs(job: &Value) -> Option<i64> {
    match (epoch(&job["started_at"]), epoch(&job["completed_at"])) {
        (Some(from), Some(to)) if to >= from => Some(to - from),
        _ => None,
    }
}

fn icon(job: &Value) -> &'static str {
    match job["conclusion"].as_str() {
        Some("success") => "✅",
        Some("failure" | "timed_out") => "❌",
        Some("skipped") => "⏭️",
        Some("cancelled") => "🚫",
        _ if job["status"] == "in_progress" => "🔄",
        _ => "⏸️",
    }
}

fn percent(part: u64, whole: u64) -> Option<u64> {
    (whole > 0).then(|| (part as f64 * 100.0 / whole as f64).round() as u64)
}

/// The notes of a job row: only what helps a reader, the full cache latencies go under "Cache details".
fn notes(job: &Value, s: &Stats) -> String {
    let mut notes: Vec<String> = Vec::new();
    notes.extend(s.cache.and_then(|c| percent(c.hits, c.hits + c.misses)).map(|p| format!("build cache {p}% hit")));
    notes.extend(s.cache.filter(|c| c.quota > 0).map(|c| format!("⚠️ Object Storage quota exceeded: {} cache write(s) refused", c.quota)));
    notes.extend(s.nx.map(|(r, t)| format!("Nx replayed {r} of {t}")));
    notes.extend(s.layers.map(|(c, t)| format!("docker layers cached {c} of {t}")));
    notes.extend(s.eas.clone());
    notes.extend(s.compiler.clone());
    notes.extend(slowest_step(job));
    notes.join("; ")
}

/// One row of the jobs table: its number (the one the chart's bars carry), its state, its name with the notes under it, how long it took or has run.
fn job_row(job: &Value, s: &Stats, index: usize, now: i64) -> String {
    let name = cell(&text(job, "name"));
    let name = match text(job, "html_url").as_str() {
        "" => name,
        url => format!("[{name}]({url})"),
    };
    let skipped = job["conclusion"] == "skipped";
    let took = match job["status"].as_str() {
        Some("completed") if skipped => "-".to_string(),
        Some("completed") => took(job),
        Some("in_progress") => format!("🔄 {}", epoch(&job["started_at"]).map_or("running".to_string(), |a| format!("{} so far", seconds((now - a).max(0))))),
        _ => "⏸️ queued".to_string(),
    };
    let step = (job["status"] == "in_progress").then(|| job["steps"].as_array().and_then(|st| st.iter().find(|x| x["status"] == "in_progress")).map(|x| text(x, "name"))).flatten();
    let mut notes = notes(job, s);
    if let Some(step) = step {
        notes = if notes.is_empty() { format!("in: {step}") } else { format!("in: {step}; {notes}") };
    }
    let name = if notes.is_empty() { name } else { format!("{name}<br><sub>{}</sub>", cell(&notes)) };
    format!("| {} {index} | {name} | {took} |\n", icon(job))
}

fn cache_details(rows: &[(String, Cache)]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n<details><summary>Cache details (hits, latency per job)</summary>\n\n| Job | Hits | Misses | Puts | Get latency | Put latency |\n|---|---|---|---|---|---|\n");
    for (name, c) in rows {
        out.push_str(&format!("| {} | {} | {} | {} | {} (max {:.0} ms) | {} (max {:.0} ms) |\n", cell(name), c.hits, c.misses, c.puts, mean(c.get_ms, c.gets), c.get_max, mean(c.put_ms, c.put_calls), c.put_max));
    }
    out.push_str("\n</details>\n");
    out
}

fn crates_table(rows: &[(String, String, bool)]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let replayed = rows.iter().filter(|(_, _, hit)| *hit).count();
    let mut out = format!("\n<details><summary>Flow tests by crate ({} ran, {replayed} replayed from the cache)</summary>\n\n| Crate | Job | Result |\n|---|---|---|\n", rows.len() - replayed);
    for (name, job, hit) in rows.iter().take(60) {
        out.push_str(&format!("| {} | {} | {} |\n", cell(name), cell(job), if *hit { "replayed from the cache" } else { "ran" }));
    }
    out.push_str("\n</details>\n");
    out
}

/// The e2e units of this commit's published runs, from the file `wf test results --json` wrote: one collapsed block with the counts in its
/// summary, open only when a unit failed, the failing rows first, then the slowest.
fn units_table(env: &Env) -> (String, Vec<String>) {
    let Some(path) = &env.results else { return (String::new(), Vec::new()) };
    let Ok(raw) = std::fs::read_to_string(path) else { return (String::new(), Vec::new()) };
    let start = raw.find('{').unwrap_or(0);
    let Ok(doc) = serde_json::from_str::<Value>(&raw[start..]) else { return (String::new(), Vec::new()) };
    let mut runs: Vec<&Value> = doc["runs"].as_array().map(|a| a.iter().filter(|r| r["sha"] == env.sha.as_str()).collect()).unwrap_or_default();
    if runs.is_empty() {
        return (String::new(), Vec::new());
    }
    // a unit that ran again keeps its newest run
    runs.sort_by_key(|r| (text(r, "platform"), text(r, "test"), text(r, "unit"), text(r, "publishedAt")));
    let mut newest: Vec<&Value> = Vec::new();
    for r in runs {
        let same = |o: &&Value| ["platform", "test", "unit"].iter().all(|k| text(o, k) == text(r, k));
        match newest.last_mut().filter(|o| same(o)) {
            Some(last) => *last = r,
            None => newest.push(r),
        }
    }
    let verdict = |r: &Value| text(r, "verdict").to_lowercase();
    let is_failed = |r: &Value| matches!(verdict(r).as_str(), "fail" | "failed" | "error");
    let is_passed = |r: &Value| matches!(verdict(r).as_str(), "pass" | "passed" | "ok" | "success");
    let (passed, failed) = (newest.iter().filter(|r| is_passed(r)).count(), newest.iter().filter(|r| is_failed(r)).count());
    let other = newest.len() - passed - failed;
    newest.sort_by(|a, b| is_failed(b).cmp(&is_failed(a)).then(b["durationS"].as_f64().unwrap_or(0.0).total_cmp(&a["durationS"].as_f64().unwrap_or(0.0))));
    let named: Vec<String> = newest.iter().filter(|r| is_failed(r)).take(5).map(|r| format!("{} {}", text(r, "test"), text(r, "unit")).trim().to_string()).collect();
    let mut counts = format!("{passed} passed, {failed} failed");
    if other > 0 {
        counts.push_str(&format!(", {other} other"));
    }
    let open = if failed > 0 { " open" } else { "" };
    let mut out = format!("\n<details{open}><summary>🧪 E2E units: {counts}</summary>\n\n| Platform | Test | Unit | Verdict | Took | App start |\n|---|---|---|---|---|---|\n");
    for r in newest.iter().take(UNIT_ROWS) {
        let (took, start) = (r["durationS"].as_f64().map_or("-".to_string(), |d| format!("{d:.1} s")), r["startupS"].as_f64().map_or("-".to_string(), |d| format!("{d:.1} s ({})", text(r, "appStart"))));
        out.push_str(&format!("| {} | {} | {} | {} | {} | {} |\n", cell(&text(r, "platform")), cell(&text(r, "test")), cell(&text(r, "unit")), cell(&text(r, "verdict")), took, start));
    }
    if newest.len() > UNIT_ROWS {
        out.push_str(&format!("\n... and {} more\n", newest.len() - UNIT_ROWS));
    }
    out.push_str("\n</details>\n");
    (out, named)
}

fn flag(value: f64, orange: f64, red: f64) -> &'static str {
    if value >= red {
        "🔴"
    } else if value >= orange {
        "🟠"
    } else {
        "🟢"
    }
}

/// The runners' own numbers for a labelled pipeline (GitHub-hosted jobs are machines of their own, so the VM's history says nothing about
/// them): every job leaves `stats-<job>.jsonl` (one `{t, cpu, memUsedMb, memTotalMb, load1, ...}` per sample) in `WF_CI_RUNNER_STATS_DIR`.
fn runner_section(env: &Env, running: bool) -> String {
    let heading = format!("\n{RUNNERS}\n\n");
    // only the report job knows the sampler directory: a live update from another job must still keep the heading
    if var("WF_CI_RUNNER_STATS_DIR").is_none() {
        return format!("{heading}{}\n", pending(running, "the first runner samples", "no runner samples were stored for this run"));
    }
    let all = crate::infrastructure::ci_telemetry::runner_samples();
    let rows: Vec<RunnerRow> = all
        .iter()
        .map(|(name, samples)| {
            let series = |key: &str| samples.iter().filter_map(|s| s[key].as_f64()).collect::<Vec<f64>>();
            let (cpu, mem, load) = (series("cpu"), series("memUsedMb"), series("load1"));
            let (cores, total_mb) = crate::infrastructure::ci_telemetry::machine(samples);
            let avg = |v: &[f64]| if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 };
            let peak = |v: &[f64]| v.iter().cloned().fold(0.0, f64::max);
            let resources = crate::infrastructure::ci_resources::job_resources(&env.run, name, "", samples);
            RunnerRow {
                job: name.clone(),
                cpu: (avg(&cpu), peak(&cpu)),
                mem_mb: (avg(&mem), peak(&mem)),
                total_mb: total_mb.unwrap_or(0.0),
                load_peak: peak(&load),
                samples: samples.len(),
                cores,
                extra: crate::infrastructure::ci_telemetry::extra_columns(samples, resources.as_ref()),
            }
        })
        .collect();
    if rows.is_empty() {
        return format!("{heading}{}\n", pending(running, "the first runner samples", "no runner samples were stored for this run"));
    }
    format!("{heading}{}", runner_block(&rows))
}

/// One job's line of the runners table: CPU and memory as (average, peak), the machine, and the sampler's extra columns already formatted.
pub(crate) struct RunnerRow {
    pub job: String,
    pub cpu: (f64, f64),
    pub mem_mb: (f64, f64),
    pub total_mb: f64,
    pub load_peak: f64,
    pub samples: usize,
    pub cores: Option<u32>,
    pub extra: String,
}

/// The runners as stored for a finished run (the sampler columns of `CI_JOB`), laid out like the live ones.
pub(crate) fn runner_rows_of(resources: &[wf_bucket::ci_db::JobResources]) -> Vec<RunnerRow> {
    resources
        .iter()
        .map(|r| RunnerRow {
            job: r.job.clone(),
            cpu: (r.cpu_avg, r.cpu_max),
            mem_mb: (r.mem_avg_mb, r.mem_peak_mb),
            total_mb: r.mem_total_mb,
            load_peak: r.load1_max,
            samples: r.samples.max(0) as usize,
            cores: u32::try_from(r.cores).ok().filter(|c| *c > 0),
            extra: crate::infrastructure::ci_telemetry::extra_columns_of(&|_| true, Some(r)),
        })
        .collect()
}

/// The sentence naming the machines and the table of what each job's runner did.
pub(crate) fn runner_block(rows: &[RunnerRow]) -> String {
    let mut machines: Vec<String> = rows
        .iter()
        .map(|r| format!("{} / {}", r.cores.map_or("cores not sampled".to_string(), |c| format!("{c} vCPU")), if r.total_mb > 0.0 { format!("{:.0} GB", r.total_mb / 1024.0) } else { "memory not sampled".to_string() }))
        .collect();
    machines.sort();
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for m in machines {
        match kinds.last_mut().filter(|(k, _)| *k == m) {
            Some((_, n)) => *n += 1,
            None => kinds.push((m, 1)),
        }
    }
    let sentence = kinds.iter().map(|(m, n)| format!("{m} ({n} job{})", if *n == 1 { "" } else { "s" })).collect::<Vec<_>>().join(", ");
    let lines: String = rows
        .iter()
        .map(|r| {
            let mem_pct = if r.total_mb > 0.0 { r.mem_mb.1 * 100.0 / r.total_mb } else { 0.0 };
            format!(
                "| {} {} | {:.0}% | **{:.0}%** | {:.1} GB | **{:.1} GB** ({:.0}%) | {:.1} | {} |{}\n",
                flag(r.cpu.1, 70.0, 90.0),
                cell(&r.job),
                r.cpu.0,
                r.cpu.1,
                r.mem_mb.0 / 1000.0,
                r.mem_mb.1 / 1000.0,
                mem_pct,
                r.load_peak,
                r.samples,
                r.extra
            )
        })
        .collect();
    format!(
        "Runners as sampled: {sentence}; every 5 s while the job runs.\n\n| Job | CPU busy avg | CPU busy peak | Memory avg | Memory peak | Load (1 min) peak | Samples | CPU p95 | I/O wait avg | Swap peak | Pressure cpu/mem/io | Idle s | Saturated s |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|\n{lines}"
    )
}

/// A Mermaid chart is drawn by GitHub from the text, in the comment and in the job summary.
fn mermaid(body: &str) -> String {
    format!("\n```mermaid\n{body}```\n")
}

/// How long each job took, one vertical bar per job in the order of the table (the bars carry the table's numbers), so the slow job is the
/// tall one; a bar chart in portrait, which a phone draws without scrolling sideways.
fn job_chart(shown: &[(&Value, Stats)]) -> String {
    let mut labels = Vec::new();
    let mut minutes = Vec::new();
    for (i, (job, _)) in shown.iter().enumerate() {
        if let Some(secs) = span_secs(job).filter(|_| job["conclusion"] != "skipped") {
            labels.push((i + 1).to_string());
            minutes.push(secs as f64 / 60.0);
        }
    }
    if minutes.len() < 2 {
        return String::new();
    }
    format!("\n{CHART}\n{}", bar_chart("Minutes per job (numbers as in the table)", "minutes", &labels, &minutes, 1.0, false))
}

/// A vertical bar chart of one series, its labels and the unit on the axis; the axis tops out at the next ten above the peak. With `thin`,
/// about six labels are printed (every one on a phone overlaps its neighbours) and the others get an invisible, distinct name (equal names
/// would be one category).
fn bar_chart(title: &str, unit: &str, labels: &[String], values: &[f64], floor_max: f64, thin: bool) -> String {
    xy_chart(Look { init: "", kind: "bar", floor_max, thin, precision: 1, range: None }, title, unit, labels, &[values])
}

/// Several series as lines on one set of axes, in the colours of `palette` (one `#rrggbb` per series, in order). Mermaid draws no legend, so the caller names the colours.
pub(crate) fn multi_line_chart(title: &str, unit: &str, labels: &[String], series: &[Vec<f64>], palette: &[&str]) -> String {
    let init = format!("%%{{init: {{\"themeVariables\": {{\"xyChart\": {{\"plotColorPalette\": \"{}\"}}}}}}}}%%\n", palette.join(", "));
    let series: Vec<&[f64]> = series.iter().map(Vec::as_slice).collect();
    xy_chart(Look { init: &init, kind: "line", floor_max: 1.0, thin: true, precision: 1, range: None }, title, unit, labels, &series)
}

pub(super) fn frame_line_chart(title: &str, unit: &str, labels: &[String], values: &[f64]) -> String {
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let range = if unit == "MiB" {
        ((min.min(0.0) * 1.2 - 0.05).min(0.0), max.max(0.0) * 1.2 + 0.05)
    } else {
        ((min - 1.0).floor().max(0.0), (max + 1.0).ceil())
    };
    let init = "%%{init: {\"themeVariables\": {\"xyChart\": {\"plotColorPalette\": \"#0969da\"}}}}%%\n";
    xy_chart(Look { init, kind: "line", floor_max: 1.0, thin: true, precision: 3, range: Some(range) }, title, unit, labels, &[values])
}

/// How a chart is drawn: a Mermaid init directive (or none), `bar` or `line`, the least height of the axis, and whether the labels are thinned.
struct Look<'a> {
    init: &'a str,
    kind: &'a str,
    floor_max: f64,
    thin: bool,
    precision: usize,
    range: Option<(f64, f64)>,
}

fn xy_chart(Look { init, kind, floor_max, thin, precision, range }: Look, title: &str, unit: &str, labels: &[String], series: &[&[f64]]) -> String {
    let peak = series.iter().flat_map(|s| s.iter().copied()).fold(0.0_f64, f64::max);
    let step = if peak > 100.0 { 50.0 } else if peak > 20.0 { 10.0 } else { 5.0 };
    let top = ((peak / step).ceil() * step).max(floor_max);
    let (low, high) = range.map_or_else(|| ("0".into(), format!("{top:.0}")), |(low, high)| (format!("{low:.2}"), format!("{high:.2}")));
    let every = if thin { labels.len().div_ceil(6).max(1) } else { 1 };
    let names = labels.iter().enumerate().map(|(i, l)| if i % every == 0 { format!("\"{l}\"") } else { format!("\"{}\"", "\u{200b}".repeat(i + 1)) }).collect::<Vec<_>>().join(", ");
    let plots: String = series.iter().map(|values| format!("    {kind} [{}]\n", values.iter().map(|v| format!("{v:.precision$}")).collect::<Vec<_>>().join(", "))).collect();
    mermaid(&format!("{init}xychart-beta\n    title \"{title}\"\n    x-axis [{names}]\n    y-axis \"{unit}\" {low} --> {high}\n{plots}"))
}

/// The failed jobs first, each with the step that failed, how long it took, a link and the lines of its log that say why. Jobs that
/// failed in the same step with the same cause (six deploy legs timing out on the same call) are one block, not six.
fn failures_block(failures: &[Failure], skipped: &[String]) -> String {
    let mut groups: Vec<Vec<&Failure>> = Vec::new();
    for f in failures {
        match groups.iter_mut().find(|g| g[0].step == f.step && g[0].cause == f.cause && !f.cause.is_empty()) {
            Some(group) => group.push(f),
            None => groups.push(vec![f]),
        }
    }
    let mut out = String::new();
    for group in &groups {
        let first = group[0];
        if group.len() == 1 {
            let link = if first.url.is_empty() { String::new() } else { format!(" · [open the job]({})", first.url) };
            out.push_str(&format!("> ### ❌ {} failed\n> in step **{}** after {}{link}\n>\n", html(&first.name), html(&first.step), first.took));
        } else {
            out.push_str(&format!("> ### ❌ {} jobs failed the same way\n> in step **{}**\n>\n", group.len(), html(&first.step)));
            for f in group {
                let name = if f.url.is_empty() { html(&f.name) } else { format!("[{}]({})", html(&f.name), f.url) };
                out.push_str(&format!("> - {name} · {}\n", f.took));
            }
            out.push_str(">\n");
        }
        if first.cause.is_empty() {
            out.push_str("> *no failure line in the log*\n>\n");
        } else {
            // inline code wraps on a phone, a code block would scroll sideways past the part of the line that says what happened
            let lines = first.cause.iter().map(|line| format!("<code>{}</code>", html(line))).collect::<Vec<_>>().join("<br>");
            out.push_str(&format!("> {lines}\n>\n"));
        }
    }
    if !failures.is_empty() && !skipped.is_empty() {
        let names = skipped.iter().take(SKIPPED_NAMES).map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
        let more = if skipped.len() > SKIPPED_NAMES { format!(" and {} more", skipped.len() - SKIPPED_NAMES) } else { String::new() };
        out.push_str(&format!("> Skipped because of the failure: {names}{more}.\n"));
    }
    out.push('\n');
    out
}

fn body(env: &Env, jobs: &[Value], logs: &[Result<String, String>], failures: &[Failure], skipped: &[String]) -> String {
    let (short, base) = (env.sha.chars().take(7).collect::<String>(), format!("{}/{}", env.server, env.repo));
    let run = format!("{base}/actions/runs/{}", env.run);
    let shown: Vec<(&Value, Stats)> = jobs.iter().zip(logs).filter(|(j, _)| !is_meta(j) && applies(j)).map(|(j, l)| (j, l.as_ref().map(|l| stats(l)).unwrap_or_default())).collect();
    let started = shown.iter().filter_map(|(j, _)| epoch(&j["started_at"])).min();
    let ended = shown.iter().filter_map(|(j, _)| epoch(&j["completed_at"])).max();
    let now = wf_kit::time::now_ms() as i64 / 1000;
    let running = shown.iter().any(|(j, _)| j["status"] != "completed");
    let wall = started.zip(if running { Some(now) } else { ended }).filter(|(f, t)| t >= f).map(|(f, t)| seconds(t - f));
    let failing = failing_now(&shown, now);
    let replaced = shown.iter().filter(|(j, _)| is_replaced_while_pending(j)).count();
    let cancelled = shown.iter().filter(|(j, _)| j["conclusion"] == "cancelled").count();
    let (verdict, mark) = match (running, failures.is_empty() && failing.is_empty()) {
        (true, true) => ("running", "🟡"),
        (true, false) => ("running, a job failed", "🟠"),
        (false, true) if replaced > 0 && replaced == cancelled => ("superseded by a newer run of the same inputs", "⏭️"),
        (false, true) if cancelled > 0 => ("cancelled", "🚫"),
        (false, true) => ("passed", "✅"),
        (false, false) => ("failed", "❌"),
    };
    let title = format!("## {mark} CI ({}) {verdict} · `{short}` · {}{}", env.label.as_deref().unwrap_or("GitHub-hosted"), env.branch, wall.as_ref().map_or(String::new(), |w| format!(" · {w}")));
    let mut out = format!("{}\n{title}\n[Commit `{short}`]({base}/commit/{}) · [run {}]({run}) · runner `{}`\n\n", live_marker(env), env.sha, env.run, env.runner);
    out.push_str(&failing_now_block(&failing));
    out.push_str(failures_block(failures, skipped).trim_start_matches('\n'));

    let count = |pred: &dyn Fn(&Value) -> bool| shown.iter().filter(|(j, _)| pred(j)).count();
    let (passed, failed) = (count(&|j| j["conclusion"] == "success"), count(&is_failed));
    let not_applying = jobs.iter().filter(|j| !is_meta(j) && !applies(j)).count();
    let (hits, misses) = shown.iter().filter_map(|(_, s)| s.cache).fold((0, 0), |(h, m), c| (h + c.hits, m + c.misses));
    let layers = shown.iter().filter_map(|(_, s)| s.layers).fold((0, 0), |(c, t), l| (c + l.0, t + l.1));
    let times: Vec<crate::ci_insights::JobTime> = shown.iter().map(|(j, _)| job_time(j)).collect();
    let facts: Vec<(String, crate::ci_insights::LogFacts)> = jobs.iter().zip(logs).filter(|(j, _)| !is_meta(j) && applies(j)).filter_map(|(j, l)| Some((text(j, "name"), crate::ci_insights::facts(l.as_ref().ok()?, cache_runs::session_from_line)))).collect();
    let mut glance = vec![format!("**✅ {passed} passed**")];
    glance.extend((failed > 0).then(|| format!("**❌ {failed} failed**")));
    glance.extend((replaced > 0).then(|| format!("**🚫 {replaced} replaced while pending by a newer run**")));
    let live_jobs = count(&|j| j["status"] == "in_progress");
    glance.extend((live_jobs > 0).then(|| format!("**🔄 {live_jobs} running**")));
    let queued = count(&|j| !matches!(j["status"].as_str(), Some("completed" | "in_progress")));
    glance.extend((queued > 0).then(|| format!("**⏸️ {queued} queued**")));
    glance.extend((!failures.is_empty() && !skipped.is_empty()).then(|| format!("**⏭️ {} skipped after the failure**", skipped.len())));
    glance.extend(wall.map(|w| format!("⏱️ {w}")));
    glance.extend(percent(hits, hits + misses).map(|p| format!("🗄️ build cache {p}% hit")));
    let refused: u64 = shown.iter().filter_map(|(_, s)| s.cache).map(|c| c.quota).sum();
    glance.extend((refused > 0).then(|| format!("**⚠️ Object Storage full: {refused} cache write(s) refused**")));
    glance.extend((layers.1 > 0).then(|| format!("🐳 docker layers {} of {} cached", layers.0, layers.1)));
    out.push_str(&format!("{}\n\n", glance.join(" · ")));
    let finished_jobs: Vec<&Value> = shown.iter().map(|(j, _)| *j).collect();
    let gathered = crate::infrastructure::ci_telemetry::gather(env, &finished_jobs, !running && !shown.is_empty());
    let history = Some(gathered.workflow.as_str()).filter(|w| w.contains('+')).and_then(|_| crate::infrastructure::ci_trend::History::open(&env.run).ok());
    if let Some(job) = jobs.iter().find(|job| text(job, "name").rsplit('/').next().is_some_and(|name| name.trim() == "android-performance") && job["status"] == "completed" && job["conclusion"] != "skipped") {
        let ledgers = var("WF_CI_LEDGERS");
        out.push_str(&crate::infrastructure::ci_frame_history::section(history.as_ref(), ledgers.as_deref().map(std::path::Path::new), &env.run, job["html_url"].as_str().unwrap_or(&run)));
    }
    let wall_so_far = started.filter(|_| running).map(|from| (now - from).max(0));
    let last = history.as_ref().and_then(|s| crate::infrastructure::ci_last_run::read(s, &gathered.workflow, &env.run, &base));
    let mut held = Lasts::default();
    let trend = crate::infrastructure::ci_trend::section(history.as_ref(), &gathered.workflow, &crate::infrastructure::ci_trend::Now { profile: gathered.profile.as_ref(), wall_so_far, running, jobs: &finished_jobs });
    let (idle, todo) = crate::infrastructure::ci_actions::section(history.as_ref(), &gathered);
    let telemetry = crate::infrastructure::ci_telemetry::section(&gathered, &failed_names(failures));
    let line = |text: &str, what: &str, why: &str| if text.is_empty() { format!("{}\n\n", pending(running, what, why)) } else { format!("{text}\n\n") };
    out.push_str(&line(&telemetry.headline, "the run to finish for its wall, runner time and parallel efficiency", "no job ran to completion, so the run has no profile"));
    out.push_str(&line(&telemetry.verdict, "the run to finish for its critical path and fixed cost", "the profile has nothing to single out"));

    let counted: Vec<crate::ci_insights::JobTime> = shown
        .iter()
        .map(|(j, _)| {
            let mut t = job_time(j);
            if running && j["status"] == "in_progress" {
                t.ended = t.started.map(|_| now);
            }
            t
        })
        .collect();
    let slot = |heading: &str, section: String, what: &str, why: &str| crate::ci_skeleton::slot(heading, section, running, what, why);
    out.push_str(&slot(WHERE_TIME, crate::ci_insights::where_time_went(&counted, &facts, running), "the first job to start", "no job ran"));
    out.push_str(&format!("\n{JOBS}\n\n| | Job | Took |\n|---|---|---|\n"));
    let mut crates: Vec<(String, String, bool)> = Vec::new();
    let mut caches: Vec<(String, Cache)> = Vec::new();
    for (index, (job, job_stats)) in shown.iter().enumerate() {
        out.push_str(&job_row(job, job_stats, index + 1, now));
        crates.extend(job_stats.crates.iter().map(|(name, hit)| (name.clone(), text(job, "name"), *hit)));
        caches.extend(job_stats.cache.map(|c| (text(job, "name"), c)));
    }
    if not_applying > 0 {
        out.push_str(&format!("\n⏭️ {not_applying} job{} of the shared pipeline did not apply to this workflow\n", if not_applying == 1 { "" } else { "s" }));
    }
    let fixed = if telemetry.tables.is_empty() { String::new() } else { format!("\n{FIXED_COST}\n{}", telemetry.tables) };
    out.push_str(&slot(FIXED_COST, fixed, "the first finished job", "no job ran a setup step or waited for a runner"));
    out.push_str(&slot(CHART, job_chart(&shown), "two finished jobs", "fewer than two jobs have a time to chart"));
    out.push_str(&trend);
    let prev = |pick: &dyn Fn(&crate::infrastructure::ci_last_run::LastRun) -> &str| last.as_ref().map(|l| (l.label.as_str(), pick(l)));
    let wait = |waits_for, why_none| Wait { running, waits_for, why_none };
    out.push_str(&crate::ci_skeleton::summary_table(&mut held, IDLE, prev(&|l| &l.idle), &idle, "**Overhead**", wait("the first step with CPU samples", "no step has CPU samples over it")));
    out.push_str(&crate::ci_skeleton::blocks(&mut held, TODO, prev(&|l| &l.todo), &todo, wait("the run to finish", "no signal is amber or red")));
    if env.label.is_some() {
        out.push_str(&crate::ci_skeleton::summary_table(&mut held, RUNNERS, prev(&|l| &l.runners), &runner_section(env, running), "Runners as sampled:", wait("the first runner samples", "no runner samples were stored for this run")));
    }
    // the report job (it has the jobs' databases, or a history file) reads the database for why tasks ran and how each stage replayed over the last runs
    let reads_database = !running && (var("WF_CI_LEDGERS").is_some() || var("WF_CI_DB_FILE").is_some());
    let database = reads_database.then(|| crate::infrastructure::ci_cache_misses::Analysis::open(&env.run, &crate::infrastructure::ci_cache_misses::local_files()).and_then(|a| crate::infrastructure::ci_cache_misses::analyse(&a)));
    let rates = match &database {
        Some(Ok(found)) => crate::infrastructure::ci_cache_misses::rates_block(&found.rates),
        _ => String::new(),
    };
    let cache = crate::ci_insights::cache_section(&cache_rows(&shown, &facts), &facts);
    let cache = match (cache.is_empty(), rates.is_empty()) {
        (_, true) => cache,
        (true, false) => format!("\n{CACHE}\n{rates}"),
        (false, false) => format!("{cache}{rates}"),
    };
    out.push_str(&crate::ci_skeleton::summary_table(&mut held, CACHE, prev(&|l| &l.cache), &cache, "**Whole run:**", wait("the first finished job", "no job reported a cache")));
    let finished: Vec<(String, String)> = jobs.iter().zip(logs).filter(|(j, _)| !is_meta(j) && applies(j)).filter_map(|(j, l)| Some((text(j, "name"), l.as_ref().ok()?.clone()))).collect();
    let health = crate::infrastructure::ci_cache_health::section(&crate::infrastructure::ci_cache_health::assess(&finished, crate::infrastructure::ci_cache_health::seeded(env)));
    out.push_str(&crate::ci_skeleton::blocks(&mut held, CACHE_HEALTH, prev(&|l| &l.health), &health, wait("the first finished job log", "no job log held a cache event")));
    let mut cache_problems = crate::infrastructure::ci_cache_misses::problems_in_logs(&finished);
    if let Some(Ok(found)) = &database {
        // the log names the job the reader knows; the database only adds a failure whose log was not read
        for p in crate::infrastructure::ci_cache_misses::problems_in_events(&found.events) {
            if !cache_problems.iter().any(|q| (&q.layer, &q.phase, &q.key) == (&p.layer, &p.phase, &p.key)) {
                cache_problems.push(p);
            }
        }
    }
    let problems = crate::infrastructure::ci_cache_misses::problems_section(&cache_problems, database.as_ref(), running);
    out.push_str(&crate::ci_skeleton::blocks(&mut held, CACHE_PROBLEMS, prev(&|l| &l.problems), &problems, wait("the first finished job log", "no cache restore failed")));
    out.push_str(&crate::ci_skeleton::blocks(&mut held, SLOWEST_STEPS, prev(&|l| &l.steps), &crate::ci_insights::slowest_steps(&times), wait("the first finished job", "no job has a step of five seconds or more")));
    let (units, _) = units_table(env);
    out.push_str(&telemetry.details);
    out.push_str(&units);
    out.push_str(&cache_details(&caches));
    out.push_str(&crate::ci_insights::cost_block(&facts, crate::infrastructure::ci_telemetry::common_cores(&crate::infrastructure::ci_telemetry::runner_samples()).or_else(|| env.label.is_none().then_some(2))));
    out.push_str(&crates_table(&crates));
    out.push_str(&crate::ci_insights::detail_blocks(&facts));
    for f in failures.iter().filter(|f| !f.more.is_empty()) {
        let block = details(f);
        if out.len() + held.weight() + block.len() <= BODY_CAP - RESERVED {
            out.push_str(&block);
        }
    }
    let assembled = out;
    let mut out = held.fill(&assembled, false);
    if out.len() > BODY_CAP - RESERVED {
        out = held.fill(&assembled, true);
    }
    if out.len() > BODY_CAP {
        let mut cut_at = BODY_CAP - RESERVED;
        while !out.is_char_boundary(cut_at) {
            cut_at -= 1;
        }
        out.truncate(cut_at);
        out.push_str("\n\n*The rest is in the run.*\n");
    }
    out
}

/// The jobs still running with a step that already went red: (job, step, link, how long the job has run), so the report shows a failure while the job's other steps go on.
fn failing_now(jobs: &[(&Value, Stats)], now: i64) -> Vec<(String, String, String, String)> {
    jobs.iter()
        .filter(|(j, _)| j["status"] == "in_progress")
        .filter_map(|(j, _)| {
            let step = j["steps"].as_array()?.iter().find(|s| matches!(s["conclusion"].as_str(), Some("failure" | "timed_out")))?;
            let ran = epoch(&j["started_at"]).map_or_else(|| "-".to_string(), |from| seconds((now - from).max(0)));
            Some((text(j, "name"), text(step, "name"), text(j, "html_url"), ran))
        })
        .collect()
}

fn failing_now_block(rows: &[(String, String, String, String)]) -> String {
    let mut out = String::new();
    for (name, step, url, ran) in rows {
        let link = if url.is_empty() { String::new() } else { format!(" · [open the job]({url})") };
        out.push_str(&format!("> ### 🟠 {} failing now\n> step **{}** is red, the job still runs ({ran} in){link}\n>\n", html(name), html(step)));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

fn failed_names(failures: &[Failure]) -> Vec<String> {
    failures.iter().map(|f| f.name.clone()).collect()
}

fn job_time(job: &Value) -> crate::ci_insights::JobTime {
    let (started, ended) = (epoch(&job["started_at"]), epoch(&job["completed_at"]));
    let mut steps: Vec<(String, i64)> = job["steps"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|s| !text(s, "name").starts_with("Post ") && !text(s, "name").starts_with("Set up") && !text(s, "name").starts_with("Complete"))
        .filter_map(|s| Some((text(s, "name"), epoch(&s["completed_at"])? - epoch(&s["started_at"])?)))
        .filter(|(_, t)| *t >= 5)
        .collect();
    steps.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    let queued = started.zip(epoch(&job["created_at"])).map(|(s, c)| (s - c).max(0));
    crate::ci_insights::JobTime { name: text(job, "name"), started, ended, queued, steps }
}

fn cache_rows(shown: &[(&Value, Stats)], facts: &[(String, crate::ci_insights::LogFacts)]) -> Vec<crate::ci_insights::CacheFacts> {
    shown
        .iter()
        .map(|(j, s)| {
            let name = text(j, "name");
            let facts = facts.iter().find(|(n, _)| *n == name).map(|(_, facts)| facts);
            crate::ci_insights::CacheFacts {
                build: s.cache.map(|c| (c.hits, c.misses, c.puts, if c.gets == 0 { 0.0 } else { c.get_ms / c.gets as f64 })),
                nx: s.nx,
                layers: s.layers,
                sccache: facts.and_then(|f| f.sccache),
                pnpm: facts.and_then(|f| f.pnpm),
                name,
            }
        })
        .collect()
}

/// The jobs skipped from the first failure on: one skipped earlier was the plan's choice, not the failure's.
fn skipped_after(jobs: &[Value], failed: &[&Value]) -> Vec<String> {
    let first = failed.iter().filter_map(|j| epoch(&j["completed_at"])).min();
    let after = |job: &Value| match (first, epoch(&job["completed_at"])) {
        (Some(first), Some(at)) => at >= first,
        _ => true,
    };
    jobs.iter().filter(|j| j["conclusion"] == "skipped" && after(j)).map(|j| text(j, "name")).collect()
}

/// The id of the comment under `list` (an API path) that carries `marker`, if any.
fn find_comment(env: &Env, list: &str) -> Result<Option<u64>, String> {
    let run = env.run.parse::<u64>().unwrap_or(0);
    let ours = |c: &Value| c["user"]["login"] == "github-actions[bot]" && c["body"].as_str().and_then(crate::infrastructure::ci_prune::marker_parts).is_some_and(|(f, r)| f.is_empty() && r == run);
    for page in 1..=5 {
        let url = format!("{}{list}?per_page=100&page={page}", env.api);
        let comments = json_of(send(env, "GET", &url, None)?, "listing the comments")?;
        let comments = comments.as_array().cloned().unwrap_or_default();
        if let Some(found) = comments.iter().find(|c| ours(c)) {
            return Ok(found["id"].as_u64());
        }
        if comments.len() < 100 {
            break;
        }
    }
    Ok(None)
}

/// Creates the comment under `list`, or updates the one this run already made, whichever runner wrote it (never another run's).
fn post_comment(env: &Env, list: &str, on_commit: bool, body: &str) -> Result<(&'static str, Value), String> {
    let (method, url, action) = match find_comment(env, list)? {
        Some(id) => ("PATCH", format!("{}/repos/{}/{}comments/{id}", env.api, env.repo, if on_commit { "" } else { "issues/" }), "updated"),
        None => ("POST", format!("{}{list}", env.api), "created"),
    };
    let posted = json_of(send(env, method, &url, Some(&json!({ "body": body })))?, "posting the comment")?;
    Ok((action, posted["id"].clone()))
}

/// The open pull request of the branch: its number and its head sha (absent when GitHub did not say).
pub(crate) fn open_pr(env: &Env) -> Result<Option<(u64, Option<String>)>, String> {
    let owner = env.repo.split('/').next().unwrap_or_default();
    let url = format!("{}/repos/{}/pulls?head={owner}:{}&state=open&per_page=1", env.api, env.repo, env.branch);
    let found = json_of(send(env, "GET", &url, None)?, "finding the pull request")?;
    Ok(found.as_array().and_then(|a| a.first()).and_then(|p| Some((p["number"].as_u64()?, p["head"]["sha"].as_str().map(str::to_string)))))
}

/// A job that is a row of the report: it ran, is running or is waiting for a runner. The jobs of the shared pipeline that the caller's `stages` or
/// `area` left out are skipped (or never expanded) and are one count under the table.
fn applies(job: &Value) -> bool {
    job["conclusion"] != "skipped" && job["unexpanded"] != true
}

/// The jobs that are not part of what the report is about: the report itself and the budget that runs after it.
pub(crate) fn is_meta(job: &Value) -> bool {
    matches!(wf_bucket::job_name::job_name(&text(job, "name")), "report" | "budget")
}

/// A finished job's log, kept on the runner for the run so each update of the comment does not download every earlier log again.
pub(crate) fn cached_log(env: &Env, job: &Value) -> Result<String, String> {
    let dir = var("WF_CI_LOG_CACHE").map(std::path::PathBuf::from).or_else(|| var("HOME").map(|h| std::path::PathBuf::from(h).join(".cache/wf/ci-logs")));
    let file = dir.as_ref().map(|d| d.join(&env.run).join(format!("{}.log", job["id"].as_u64().unwrap_or(0))));
    if let Some(text) = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) {
        return Ok(text);
    }
    let log = read_log(env, job)?;
    if let Some(file) = &file {
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, &log);
        if let Some(dir) = &dir {
            // a run's logs are only wanted while it runs: the older runs' go
            for old in std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy() != env.run) {
                if old.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(86_400)) {
                    let _ = std::fs::remove_dir_all(old.path());
                }
            }
        }
    }
    Ok(log)
}

/// What the report says about the run now: its comment text, and which jobs failed.
pub(crate) struct Report {
    pub body: String,
    pub failed: Vec<String>,
}

/// The report of the run as it stands: the jobs so far, the logs of the finished ones, and the VM's numbers.
pub(crate) fn report(env: &Env) -> Result<Report, String> {
    let jobs = list_jobs(env)?;
    let failed: Vec<&Value> = jobs.iter().filter(|j| is_failed(j) && !is_meta(j)).collect();
    let logs: Vec<Result<String, String>> = jobs.iter().map(|j| if matches!(j["conclusion"].as_str(), Some("success" | "failure" | "timed_out")) && !is_meta(j) { cached_log(env, j) } else { Err("not run".to_string()) }).collect();
    let failures: Vec<Failure> = jobs.iter().zip(&logs).filter(|(j, _)| is_failed(j) && !is_meta(j)).map(|(j, log)| failure(env, j, log)).collect();
    let body = redact(&body(env, &jobs, &logs, &failures, &skipped_after(&jobs, &failed)), &env.token);
    Ok(Report { body, failed: failed.iter().map(|j| text(j, "name")).collect() })
}

/// The comments of the pull request with their ids, authors and bodies.
fn pr_comments(env: &Env, pr: u64) -> Result<Vec<Value>, String> {
    let mut found = Vec::new();
    for page in 1..=10 {
        let url = format!("{}/repos/{}/issues/{pr}/comments?per_page=100&page={page}", env.api, env.repo);
        let comments = json_of(send(env, "GET", &url, None)?, "listing the comments")?;
        let comments = comments.as_array().cloned().unwrap_or_default();
        let full = comments.len() >= 100;
        found.extend(comments);
        if !full {
            break;
        }
    }
    Ok(found)
}

const DASHBOARD_FLAVOR: &str = ":ci-observatory";
const RETIRED_PIPELINES: &[&str] = &[
    ":mobile-build-publish-release-testing",
    ":mobile-core-lint-pre-release-testing",
    ":backend-build-deploy-release-testing",
    ":backend-core-lint-pre-release-testing",
    ":cli-build-publish-release-testing",
    ":cli-core-lint-pre-release-testing",
];

fn bot_marker(comment: &Value) -> Option<(String, u64)> {
    if !crate::infrastructure::ci_prune::is_bot(comment) {
        return None;
    }
    crate::infrastructure::ci_prune::marker_parts(comment["body"].as_str()?)
}

/// The ids of this pipeline's comments on the pull request, lowest first.
fn mine_of(env: &Env, comments: &[Value]) -> Vec<u64> {
    let (flavor, run) = (flavor(env), env.run.parse::<u64>().unwrap_or(0));
    let mut ids: Vec<u64> = comments.iter()
        .filter(|comment| bot_marker(comment).is_some_and(|(name, id)| name == flavor && (flavor == DASHBOARD_FLAVOR || id == run)))
        .filter_map(|comment| comment["id"].as_u64()).collect();
    ids.sort_unstable();
    ids
}

fn delete_comment(env: &Env, id: u64) -> Result<(), String> {
    send(env, "DELETE", &format!("{}/repos/{}/issues/comments/{id}", env.api, env.repo), None).map(|_| ())
}

/// Makes this run's comment the one comment of the run: edited in place (the lowest id when a race made two), created when the run has none
/// yet and converged to one when another writer created one at the same time; then the comments of older heads are pruned.
pub(crate) fn sync_live(env: &Env, pr: u64, head: Option<&str>, body: &str) -> Result<(&'static str, Value), String> {
    let comments_url = format!("{}/repos/{}/issues/comments", env.api, env.repo);
    let all = pr_comments(env, pr)?;
    let (flavor, run) = (flavor(env), env.run.parse::<u64>().unwrap_or(0));
    let newer = all.iter().any(|comment| bot_marker(comment).is_some_and(|(name, id)| name == flavor && id > run));
    if newer {
        // a newer run of this workflow owns the comment: writing would only be pruned and re-posted
        return Ok(("skipped", Value::Null));
    }
    let mine = mine_of(env, &all);
    let result = match mine.split_first() {
        Some((first, rest)) => {
            for id in rest {
                let _ = delete_comment(env, *id);
            }
            json_of(send(env, "PATCH", &format!("{comments_url}/{first}"), Some(&json!({ "body": body })))?, "updating the comment")?;
            ("updated", json!(first))
        }
        None => {
            let posted = json_of(send(env, "POST", &format!("{}/repos/{}/issues/{pr}/comments", env.api, env.repo), Some(&json!({ "body": body })))?, "posting the comment")?;
            let mut id = posted["id"].clone();
            if let Ok(now) = pr_comments(env, pr) {
                let ids = mine_of(env, &now);
                if let Some(first) = ids.first().filter(|_| ids.len() > 1) {
                    for extra in ids.iter().skip(1) {
                        delete_comment(env, *extra)?;
                    }
                    id = json!(first);
                }
            }
            ("created", id)
        }
    };
    if flavor == DASHBOARD_FLAVOR {
        for comment in all.iter().filter(|comment| bot_marker(comment).is_some_and(|(name, _)| RETIRED_PIPELINES.contains(&name.as_str()))) {
            if let Some(id) = comment["id"].as_u64() {
                delete_comment(env, id)?;
            }
        }
    } else if let Some(head) = head {
        crate::infrastructure::ci_prune::prune_pr(env, pr, head, true, false);
    }
    Ok(result)
}

pub(crate) fn dashboard_url() -> Option<String> {
    let url = var("WF_CI_DASHBOARD_URL")?;
    (url == "https://nuesslerm.github.io/mobile-learning-app/").then_some(url)
}

fn dashboard_comment(mut env: Env, url: &str) -> Result<(Env, String), String> {
    let api = format!("{}/repos/{}/actions/runs?head_sha={}&per_page=100", env.api, env.repo, env.sha);
    let response = json_of(send(&env, "GET", &api, None)?, "reading workflow status")?;
    let mut latest = std::collections::BTreeMap::new();
    for run in response["workflow_runs"].as_array().into_iter().flatten() {
        let name = run["name"].as_str().unwrap_or_default();
        let kind = name.split('+').next().unwrap_or_default();
        if matches!(kind, "mobile_core" | "mobile_build" | "cli_core" | "cli_build" | "backend_core" | "backend_build") {
            latest.entry(kind).or_insert(run);
        }
    }
    if let Some(id) = latest.values().filter_map(|run| run["id"].as_u64()).max() {
        env.run = id.to_string();
    }
    env.label = Some("CI Observatory".to_string());
    let count = |pred: &dyn Fn(&Value) -> bool| latest.values().filter(|run| pred(run)).count();
    let failed = count(&|run| matches!(run["conclusion"].as_str(), Some("failure" | "timed_out" | "action_required")));
    let active = count(&|run| run["status"] != "completed");
    let passed = count(&|run| run["conclusion"] == "success");
    let short: String = env.sha.chars().take(7).collect();
    let body = format!(
        "{}\n**CI for `{short}`** · {passed} passed · {failed} failed · {active} active\n\n[Open CI Observatory]({url}#/commit/{})",
        live_marker(&env), env.sha
    );
    Ok((env, body))
}

pub(crate) fn update_dashboard_comment(env: &Env, pr: u64, head: Option<&str>, fallback: impl FnOnce(&Env) -> Result<String, String>) -> Result<(&'static str, Value), String> {
    if let Some(url) = dashboard_url() {
        let (env, body) = dashboard_comment(env.clone(), &url)?;
        return sync_live(&env, pr, head, &body);
    }
    let body = fallback(env)?;
    sync_live(env, pr, head, &body)
}

fn attempt(dry_run: bool, names: &mut Vec<String>) -> Result<Value, String> {
    let env = Env::read()?;
    if let Some(url) = dashboard_url().filter(|_| dry_run) {
        let (_, body) = dashboard_comment(env, &url)?;
        return Ok(json!({ "ok": true, "posted": false, "dryRun": true, "body": body }));
    }
    let Report { body, failed } = report(&env)?;
    *names = failed.clone();
    if dry_run {
        return Ok(json!({ "ok": true, "posted": false, "dryRun": true, "failedJobs": names, "body": body }));
    }
    let mut out = json!({ "ok": true, "posted": false, "failedJobs": names });
    if let Some(path) = &env.summary {
        use std::io::Write;
        let wrote = std::fs::OpenOptions::new().append(true).create(true).open(path).and_then(|mut f| writeln!(f, "{body}"));
        out["summary"] = json!(wrote.is_ok());
    }
    let pr = open_pr(&env);
    if let Ok(Some((_, Some(head)))) = &pr {
        if *head != env.sha {
            out["reason"] = json!(format!("superseded: head moved to {}", head.chars().take(7).collect::<String>()));
            return Ok(out);
        }
    }
    if !failed.is_empty() && !matches!(pr, Ok(Some(_))) {
        // with a pull request the live comment holds the failure report; the commit's own comment is for a push nobody has opened a PR for
        let for_commit = body.replacen(&live_marker(&env), &marker(&env), 1);
        let (action, id) = post_comment(&env, &format!("/repos/{}/commits/{}/comments", env.repo, env.sha), true, &for_commit)?;
        (out["posted"], out["action"], out["commentId"]) = (json!(true), json!(action), id);
    }
    match pr.and_then(|pr| pr.map(|(n, head)| update_dashboard_comment(&env, n, head.as_deref(), |_| Ok(body)).map(|(action, id)| json!({ "number": n, "action": action, "commentId": id }))).transpose()) {
        Ok(pr) => out["prComment"] = pr.unwrap_or(Value::Null),
        Err(reason) => out["prComment"] = json!({ "error": redact(&reason, &env.token) }),
    }
    Ok(out)
}

/// `wf ci comment [--dry-run]`. A failure to comment is reported and never fails the step: exit 0 either way.
pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    match verb.as_str() {
        "cache-health" => return crate::infrastructure::ci_cache_health::run(rest),
        "cost" => return crate::infrastructure::ci_cost::run_verb(rest),
        "cache-misses" => return crate::infrastructure::ci_cache_misses::run(rest),
        "prune" => return crate::infrastructure::ci_prune::run(rest),
        "compiler-output" => return crate::infrastructure::ci_compiler::run(rest),
        "cargo-timings" => return crate::infrastructure::ci_cargo_timings::run(rest),
        "db" => return crate::infrastructure::ci_db_verb::run(rest),
        "observatory" => return crate::infrastructure::ci_observatory::run(rest),
        "preflight" => return crate::infrastructure::ci_preflight::run(rest),
        "live" => return crate::infrastructure::ci_live::run(rest),
        "plan" => return crate::infrastructure::ci_plan::run(rest),
        "tidy" => return crate::infrastructure::ci_tidy::run(rest),
        "timings" | "progress" | "failed" => return crate::infrastructure::ci_timings::run(verb, rest),
        "resources" => return crate::infrastructure::ci_resources::run(verb, rest),
        "concurrency" => return crate::infrastructure::ci_concurrency::run(verb, rest),
        "graph" => return crate::infrastructure::ci_graph::run(verb, rest),
        "generate" => return crate::infrastructure::ci_emit::run(verb, rest),
        "layout" => return crate::infrastructure::ci_nx_layout::run(verb, rest),
        _ => {}
    }
    if verb != "comment" {
        return None;
    }
    let dry_run = parse_spec(rest, &SPEC)?.flag("dry-run");
    let mut names = Vec::new();
    let out = attempt(dry_run, &mut names).unwrap_or_else(|reason| {
        let reason = redact(&reason, &var("GITHUB_TOKEN").unwrap_or_default());
        eprintln!("wf ci comment: {reason}");
        json!({ "ok": false, "posted": false, "failedJobs": names, "reason": reason })
    });
    println!("{out}");
    Some(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_api_path_drops_the_host_the_query_and_the_numbers() {
        // Given a jobs URL with a run id and a page, when its path is taken, then the numbers read {n} and the query is gone
        assert_eq!(super::api_path("https://api.github.com/repos/o/r/actions/runs/123/jobs?per_page=100&page=2"), "/repos/o/r/actions/runs/{n}/jobs");
        assert_eq!(super::api_path("http://127.0.0.1:8080/rate_limit"), "/rate_limit");
    }

    use super::*;

    #[test]
    fn given_noisy_telemetry_json_in_a_failed_job_log_when_excerpt_is_built_then_only_human_errors_remain() {
        let job = json!({
            "name": "react-performance (tamagui)",
            "steps": [{"name": "Measure screen commits", "conclusion": "failure"}]
        });
        let log = concat!(
            "2026-12-04T14:12:00.0Z error: unexpected argument '--report' found\n",
            "2026-12-04T14:12:01.0Z wf: nx ledger {\"tasks\":[{\"task\":\"crate-wf-mimic:cargo-flow\",\"outcome\":\"ran\",\"ms\":64875,\"passed\":false}]}\n",
            "2026-12-04T14:12:01.1Z wf: nx why {\"schema\":2,\"ok\":true,\"run\":\"47350429517\",\"misses\":[]}\n",
            "2026-12-04T14:12:02.0Z {\"ok\":true,\"run\":\"47350429517\",\"job\":\"react-performance (tamagui)\",\"failed_steps\":[\"Measure screen commits\"],\"live\":{\"ok\":false}}\n",
            "2026-12-04T14:12:03.0Z ##[error]react-performance (tamagui): Measure screen commits\n"
        );
        let (step, excerpt) = excerpt_of_log("tok", &job, log);
        assert_eq!(step, "Measure screen commits");
        assert!(excerpt.contains("error: unexpected argument '--report' found"), "{excerpt}");
        assert!(!excerpt.contains("nx ledger"), "{excerpt}");
        assert!(!excerpt.contains("nx why"), "{excerpt}");
        assert!(!excerpt.contains("failed_steps"), "{excerpt}");
        assert!(!excerpt.contains("react-performance (tamagui): Measure screen commits"), "{excerpt}");
    }

    #[test]
    fn a_run_of_several_areas_reports_the_jobs_of_its_own_area_and_the_shared_ones() {
        // Given jobs of two areas and the shared build
        let job = |n: &str| json!({ "name": n });

        // When the jobs of cli_core are picked
        let kept: Vec<bool> = ["cli_core / plan", "mobile_core / plan", "ci / wf-build", "cli_core / ios-e2e-tests / simulator"].iter().map(|n| super::in_area(&job(n), Some("cli_core"))).collect();

        // Then its own and the shared ones stay, and without an area every job does
        assert_eq!(kept, [true, false, true, true]);
        assert!(super::in_area(&job("mobile_core / plan"), None));
    }
}
