//! What a job knows about its run, and what it tells the runner: outputs, the summary, annotations, log groups and masked values.
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a person does when the host refuses or no job set it up.
pub const SIGN_IN: &str = "set GITHUB_TOKEN and GITHUB_REPOSITORY, or sign in with `gh auth login`";
/// The variables a verb about one run needs.
pub const REQUIRED: [&str; 4] = ["GITHUB_TOKEN", "GITHUB_REPOSITORY", "GITHUB_RUN_ID", "GITHUB_SHA"];

/// What started the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Push,
    Manual,
    Schedule,
    Other,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// Whether this process runs in a job of the host.
pub fn active() -> bool {
    var("GITHUB_ACTIONS").is_some_and(|value| value == "true")
}

pub fn run() -> Option<String> {
    var("GITHUB_RUN_ID")
}

/// The run and the commit it is for, for a verb that is about one run.
pub fn run_and_commit() -> Result<(String, String), String> {
    Ok((run().ok_or("GITHUB_RUN_ID is not set")?, commit().ok_or("GITHUB_SHA is not set")?))
}

/// 1 for the first try of a run, one more for each re-run.
pub fn attempt() -> Option<String> {
    var("GITHUB_RUN_ATTEMPT")
}

pub fn commit() -> Option<String> {
    var("GITHUB_SHA")
}

pub fn branch() -> Option<String> {
    var("GITHUB_REF_NAME")
}

/// The full git ref the run is for (`refs/heads/dev`).
pub fn git_ref() -> Option<String> {
    var("GITHUB_REF")
}

pub fn repository() -> Option<String> {
    var("GITHUB_REPOSITORY")
}

pub fn workflow() -> Option<String> {
    var("GITHUB_WORKFLOW")
}

/// The job's key in its workflow.
pub fn key() -> Option<String> {
    var("GITHUB_JOB")
}

/// The job's name as the host shows it when the workflow sets `WF_CI_JOB_NAME` (`tests 3/36`), else its key.
pub fn name() -> Option<String> {
    var("WF_CI_JOB_NAME").or_else(key)
}

pub fn runner() -> Option<String> {
    var("RUNNER_NAME")
}

pub fn token() -> Option<String> {
    var("GITHUB_TOKEN")
}

/// The folder the runner empties when the job ends.
pub fn temp_dir() -> Option<PathBuf> {
    var("RUNNER_TEMP").map(PathBuf::from)
}

/// What started the run, in the host's own word.
pub fn event() -> Option<String> {
    var("GITHUB_EVENT_NAME")
}

pub fn trigger() -> Option<Trigger> {
    event().map(|event| match event.as_str() {
        "push" => Trigger::Push,
        "workflow_dispatch" => Trigger::Manual,
        "schedule" => Trigger::Schedule,
        _ => Trigger::Other,
    })
}

/// The page of this run.
pub fn run_url() -> Option<String> {
    let server = var("GITHUB_SERVER_URL")?;
    Some(format!("{}/{}/actions/runs/{}", server.trim_end_matches('/'), repository()?, run()?))
}

fn append(path: &Path, text: &str) -> std::io::Result<()> {
    OpenOptions::new().create(true).append(true).open(path)?.write_all(text.as_bytes())
}

/// The file behind the job's summary page.
pub fn summary_file() -> Option<PathBuf> {
    var("GITHUB_STEP_SUMMARY").map(PathBuf::from)
}

/// Whether a variable is the host's own, which no child of a recording may see.
pub fn owns(name: &str) -> bool {
    name.starts_with("GITHUB_")
}

/// Adds the text to the job's summary page; `false` outside a job, which has none.
pub fn summarize(text: &str) -> Result<bool, String> {
    let Some(path) = summary_file() else { return Ok(false) };
    append(&path, &format!("{text}\n")).map(|()| true).map_err(|error| format!("cannot write the job summary: {error}"))
}

/// Sets the step's outputs, which later steps and jobs read.
pub fn set_outputs<K: AsRef<str>, V: std::fmt::Display>(outputs: &[(K, V)]) -> Result<(), String> {
    let path = var("GITHUB_OUTPUT").map(PathBuf::from).ok_or("no step of a CI job reads outputs here")?;
    let mut text = String::new();
    for (key, value) in outputs {
        let (key, value) = (key.as_ref(), value.to_string());
        if value.contains('\n') {
            return Err(format!("the output {key} has more than one line"));
        }
        text.push_str(&format!("{key}={value}\n"));
    }
    append(&path, &text).map_err(|error| format!("cannot write the step's outputs: {error}"))
}

/// `%`, CR and LF the way the runner reads them.
fn escaped(text: &str) -> String {
    text.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}

/// The line that shows an error on the run's page.
pub fn error_line(title: &str, message: &str) -> String {
    format!("::error title={title}::{}", escaped(message))
}

/// The line that shows a warning on the run's page.
pub fn warning_line(title: &str, message: &str) -> String {
    format!("::warning title={title}::{}", escaped(message))
}

/// The line that hides `value` in everything the job logs after it.
pub fn mask_line(value: &str) -> String {
    format!("::add-mask::{value}")
}

/// The log lines as one block the reader opens.
pub fn grouped(title: &str, body: &str) -> String {
    format!("::group::{title}\n{body}\n::endgroup::")
}

/// Whether a block of a job's log is what every runner prints about itself before the job's own steps.
pub fn is_runner_preamble(title: &str) -> bool {
    matches!(
        title,
        "Runner Image Provisioner"
            | "Operating System"
            | "Runner Image"
            | "GITHUB_TOKEN Permissions"
            | "Inputs"
            | "Environment details"
            | "Secret source: Actions"
            | "Prepare workflow directory"
            | "Prepare all required actions"
            | "Getting action download info"
            | "Complete job name"
    )
}
