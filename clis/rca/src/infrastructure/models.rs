//! `wf rca models`: the model table the rca service looked up. `--test` runs the entry tests on models and records which job types each
//! may work on.
use crate::infrastructure::dispatch_run::repo_root_from;
use crate::infrastructure::entry_tests::{self, Outcome, Tested};
use crate::infrastructure::rca_client;
use rca_core::time::iso;
use rca_ladder::entry::{EntryResult, EntryResults};
use rca_ladder::table::JOB_TYPES;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use wf_kit::args::{parse_spec, Positional, Spec};
use wf_kit::time::now_ms;

const RESULTS: &str = "libraries/rca-core/plugins/ladder/data/entry-results.json";
const AT_ONCE: usize = 6;
/// What is kept of a failed check: the record says why in one line, not all of it.
const REASON_CHARS: usize = 200;

const SPEC: Spec = Spec { values: &["test", "job", "jobs"], flags: &["refresh", "missing"], positional: Positional::None, ..Spec::NONE };

pub fn run(args: &[String]) -> Option<i32> {
    let parsed = parse_spec(args, &SPEC)?;
    let models: Vec<String> = parsed.values("test").into_iter().map(str::to_string).collect();
    let jobs = parsed.values("job");
    let (refresh, missing) = (parsed.flag("refresh"), parsed.flag("missing"));
    let answer = match models.is_empty() {
        true if missing || parsed.val("jobs").is_some() => return None,
        true => table(&jobs, refresh),
        false if refresh => return None,
        false => test(&models, &jobs, parsed.val("jobs"), missing),
    };
    let body = answer.unwrap_or_else(|why| json!({ "ok": false, "error": why }));
    println!("{body}");
    Some(if body["ok"] == true { 0 } else { 1 })
}

fn known(jobs: &[&str]) -> Result<(), String> {
    match jobs.iter().find(|job| !JOB_TYPES.contains(job)) {
        Some(unknown) => Err(format!("--job {unknown}: one of {}", JOB_TYPES.join(", "))),
        None => Ok(()),
    }
}

/// The rows in the order a ladder tries them; with job types, only the models that may work on one of them.
fn table(jobs: &[&str], refresh: bool) -> Result<Value, String> {
    known(jobs)?;
    let answered = rca_client::models(refresh)?;
    let ladders = &answered["ladderFile"]["ladders"];
    let rung = |job: &str, model: &Value| ladders[job].as_array().is_some_and(|rungs| rungs.contains(model));
    let rows = answered["rows"].as_array().ok_or("the rca service answered no model table")?;
    let models: Vec<Value> = rows
        .iter()
        .filter(|row| jobs.is_empty() || jobs.iter().any(|job| rung(job, &row["model"])))
        .map(|row| {
            let facts = &row["facts"];
            json!({
                "subscription": row["subscription"], "model": row["model"], "billing": row["billing"], "automatic": row["automatic"],
                "image": facts["image"], "tools": facts["tools"], "context": facts["context"], "price": facts["price"], "qualifiedFor": row["passed"],
            })
        })
        .collect();
    let asked_at = answered["askedAt"].as_i64().map(iso);
    Ok(json!({ "ok": true, "askedAt": asked_at, "models": models, "misses": answered["misses"] }))
}

fn test(models: &[String], jobs: &[&str], at_once: Option<&str>, missing: bool) -> Result<Value, String> {
    if let Some(bare) = models.iter().find(|m| !m.contains('/')) {
        return Err(format!("--test {bare}: name the model as <provider>/<model>"));
    }
    known(jobs)?;
    let at_once = at_once.map_or(Ok(AT_ONCE), |n| n.parse().ok().filter(|n| *n > 0).ok_or(format!("--jobs {n}: a number from 1")))?;
    let repo = repo_root_from(&std::env::current_dir().map_err(|e| e.to_string())?);
    let (root, file) = (repo.join(entry_tests::ROOT), repo.join(RESULTS));
    let tested_before = read(&file)?;
    let settled = |model: &str, job: &str| missing && tested_before.get(model).is_some_and(|r| r.passed.contains(job) || r.failed.contains_key(job));
    let mut runs = Vec::new();
    for job in JOB_TYPES.into_iter().filter(|job| jobs.is_empty() || jobs.contains(job)) {
        // By case first, so that the runs of one moment are spread over the subscriptions.
        for case in entry_tests::cases(&root, job)? {
            runs.extend(models.iter().filter(|model| !settled(model, job)).map(|model| (model.clone(), case.clone())));
        }
    }
    let today = &iso(now_ms())[..10];
    let progress = Mutex::new((Vec::new(), Ok(())));
    entry_tests::run(&root, &runs, at_once, &|tested| {
        eprintln!("{}", line(&tested));
        let (done, kept) = &mut *progress.lock().expect("no case panics");
        let (model, job) = (tested.model.clone(), tested.case.job);
        done.push(tested);
        let of_job: Vec<&Tested> = done.iter().filter(|t| t.model == model && t.case.job == job).collect();
        // A job type is recorded once its last case ended, so that a run that is stopped keeps what it learned.
        if of_job.len() == runs.iter().filter(|(m, c)| *m == model && c.job == job).count() {
            if let Err(why) = record(&file, &model, job, &of_job, today) {
                *kept = Err(why);
            }
        }
    });
    let (done, kept) = progress.into_inner().expect("no case panics");
    kept?;
    let unanswered: Vec<Value> = done
        .iter()
        .filter_map(|t| match &t.outcome {
            Outcome::Unanswered(why) => Some(json!({ "model": t.model, "job": t.case.job, "case": t.case.name, "why": why })),
            _ => None,
        })
        .collect();
    let results = read(&file)?;
    let of_models: BTreeMap<&String, &EntryResult> = models.iter().filter_map(|m| results.get_key_value(m)).collect();
    Ok(json!({ "ok": unanswered.is_empty(), "record": RESULTS, "results": of_models, "unanswered": unanswered }))
}

fn read(file: &Path) -> Result<EntryResults, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
}

fn line(t: &Tested) -> String {
    let (said, why) = match &t.outcome {
        Outcome::Passed => ("passed", String::new()),
        Outcome::Failed(why, files) => ("failed", format!("{} (in {})", reason(why), files.display())),
        Outcome::Unanswered(why) => ("unanswered", reason(why)),
    };
    format!("{said} {} {} {} {}s {why}", t.model, t.case.job, t.case.name, t.took.as_secs()).trim_end().to_string()
}

fn reason(why: &str) -> String {
    why.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(REASON_CHARS).collect()
}

/// Puts what a model's cases of one job type showed over what was known; with a case that got no answer it stays as it was.
fn record(file: &Path, model: &str, job: &str, cases: &[&Tested], today: &str) -> Result<(), String> {
    if cases.iter().any(|t| matches!(t.outcome, Outcome::Unanswered(_))) {
        return Ok(());
    }
    let failed = cases.iter().filter_map(|t| match &t.outcome {
        Outcome::Failed(why, _) => Some(format!("{}: {}", t.case.name, reason(why))),
        _ => None,
    });
    let mut results = read(file)?;
    let result = results.entry(model.to_string()).or_default();
    result.tested_at = today.to_string();
    result.passed.remove(job);
    result.failed.remove(job);
    match failed.min() {
        Some(why) => {
            result.failed.insert(job.to_string(), why);
        }
        None => {
            result.passed.insert(job.to_string());
        }
    }
    let text = serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?;
    std::fs::write(file, format!("{text}\n")).map_err(|e| format!("{}: {e}", file.display()))
}
