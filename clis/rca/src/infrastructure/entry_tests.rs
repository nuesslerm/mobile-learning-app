//! Runs the entry tests of the model table: each case is one run on the rca service pinned to the model under test; the hidden check
//! then judges, on this machine, the files the run left and the text it answered.
use crate::infrastructure::rca_client::{apply_changes, call, request, walk, Extras};
use rca_ladder::entry::directory;
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub(crate) const ROOT: &str = "libraries/rca-core/plugins/ladder/data/entry-tests";
/// Enough for a slow model on the largest case; a model that needs longer is no help to a caller that waits.
const RUN_WITHIN: Duration = Duration::from_secs(600);
const CHECK_WITHIN: Duration = Duration::from_secs(120);

#[derive(Deserialize)]
struct Asked {
    prompt: String,
    /// Whether the run writes files, or answers in text.
    writes: bool,
}

#[derive(Clone)]
pub(crate) struct Case {
    pub job: &'static str,
    pub name: String,
    at: PathBuf,
}

pub(crate) enum Outcome {
    Passed,
    /// What the check said, and the folder it ran in: that one is kept to tell a wrong answer from an unfair case.
    Failed(String, PathBuf),
    /// The model was not heard, so nothing is known about it.
    Unanswered(String),
}

pub(crate) struct Tested {
    pub model: String,
    pub case: Case,
    pub outcome: Outcome,
    pub took: Duration,
}

/// The cases of a job type, in the order of their names.
pub(crate) fn cases(root: &Path, job: &'static str) -> Result<Vec<Case>, String> {
    let dir = root.join(directory(job));
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut found: Vec<Case> = entries.flatten().filter(|e| e.path().is_dir()).map(|e| Case { job, name: e.file_name().to_string_lossy().into_owned(), at: e.path() }).collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

fn copy_into(from: &Path, to: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    walk(from, from, &mut files);
    for file in files {
        let target = to.join(&file);
        let copied = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(from.join(&file), &target));
        copied.map_err(|e| format!("{}: {e}", target.display()))?;
    }
    Ok(())
}

/// The answer of a run the model finished, or why there is none.
fn ask(case: &Case, model: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(case.at.join("case.json")).map_err(|e| format!("case.json: {e}"))?;
    let asked: Asked = serde_json::from_str(&text).map_err(|e| format!("case.json: {e}"))?;
    let sent = case.at.join("files");
    let mut files = Vec::new();
    walk(&sent, &sent, &mut files);
    let extras = Extras { session: None, agent: None, variant: None, title: None, auto: asked.writes, attach: &[], command: None };
    // A shape of its own: the stats of real work stay free of tests.
    let body = request(&asked.prompt, &format!("entry:{}", case.job), &[model.to_string()], &files, "entry-test", &extras, &sent)?;
    let answered = call(&body, RUN_WITHIN)?;
    if answered.status != 200 {
        return Err(format!("the rca service answered {}: {}", answered.status, answered.body["error"].as_str().unwrap_or("no reason given")));
    }
    if answered.body["ok"] != true {
        return Err(answered.body.pointer("/attempts/0/verdict/reason").and_then(Value::as_str).unwrap_or("the run failed without a reason").to_string());
    }
    Ok(answered.body)
}

/// Whether the check holds for the files as they were sent, with what the run changed and said laid over them.
fn judge(root: &Path, case: &Case, answer: &Value) -> Result<Outcome, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    copy_into(&case.at.join("files"), dir.path())?;
    apply_changes(dir.path(), answer["changes"].as_array().map_or(&[][..], Vec::as_slice))?;
    std::fs::write(dir.path().join("answer.txt"), answer.pointer("/output/text").and_then(Value::as_str).unwrap_or_default()).map_err(|e| e.to_string())?;
    copy_into(&case.at.join("hidden"), dir.path())?;
    std::fs::copy(root.join("kit.mts"), dir.path().join("kit.mts")).map_err(|e| format!("kit.mts: {e}"))?;
    let out = waits::output(Command::new("node").args(["--no-warnings", "check.mts"]).current_dir(dir.path()), CHECK_WITHIN);
    let why = match out {
        Ok(out) if out.status.success() => return Ok(Outcome::Passed),
        Ok(out) => [String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)].concat().trim().to_string(),
        // what the model wrote keeps the check from ending
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => format!("the check did not end within {} s", CHECK_WITHIN.as_secs()),
        Err(e) => return Err(format!("node: {e}")),
    };
    Ok(Outcome::Failed(why, dir.keep()))
}

/// Every case on every model, `at_once` at a time; each result goes to `seen` as it arrives.
pub(crate) fn run(root: &Path, models: &[String], cases: &[Case], at_once: usize, seen: &(dyn Fn(&Tested) + Sync)) -> Vec<Tested> {
    // By case first, so that the runs of one moment are spread over the subscriptions.
    let all: Vec<(&Case, &String)> = cases.iter().flat_map(|case| models.iter().map(move |model| (case, model))).collect();
    let next = AtomicUsize::new(0);
    let worker = || {
        let mut done = Vec::new();
        while let Some((case, model)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let began = Instant::now();
            let outcome = ask(case, model).and_then(|answer| judge(root, case, &answer)).unwrap_or_else(Outcome::Unanswered);
            let tested = Tested { model: model.to_string(), case: (*case).clone(), outcome, took: began.elapsed() };
            seen(&tested);
            done.push(tested);
        }
        done
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..at_once).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().flat_map(|w| w.join().expect("a worker ends")).collect()
    })
}
