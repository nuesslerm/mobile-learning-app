//! `wf rca models`: the model table. `--test` runs the entry tests on models and records which job types each may work on.
use crate::infrastructure::dispatch_run::repo_root_from;
use crate::infrastructure::entry_tests::{self, Outcome, Tested};
use rca_core::time::iso;
use rca_ladder::entry::{EntryResult, EntryResults};
use rca_ladder::table::JOB_TYPES;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wf_kit::args::{parse_spec, Positional, Spec};
use wf_kit::time::now_ms;

const RESULTS: &str = "libraries/rca-core/plugins/ladder/data/entry-results.json";
const AT_ONCE: usize = 6;
/// What is kept of a failed check: the record says why in one line, not all of it.
const REASON_CHARS: usize = 200;

const SPEC: Spec = Spec { values: &["test", "job", "jobs"], positional: Positional::None, ..Spec::NONE };

pub fn run(args: &[String]) -> Option<i32> {
    let parsed = parse_spec(args, &SPEC)?;
    let models: Vec<String> = parsed.values("test").into_iter().map(str::to_string).collect();
    if models.is_empty() {
        return None;
    }
    let body = test(&models, &parsed.values("job"), parsed.val("jobs")).unwrap_or_else(|why| json!({ "ok": false, "error": why }));
    println!("{body}");
    Some(if body["ok"] == true { 0 } else { 1 })
}

fn test(models: &[String], jobs: &[&str], at_once: Option<&str>) -> Result<Value, String> {
    if let Some(bare) = models.iter().find(|m| !m.contains('/')) {
        return Err(format!("--test {bare}: name the model as <provider>/<model>"));
    }
    if let Some(unknown) = jobs.iter().find(|job| !JOB_TYPES.contains(job)) {
        return Err(format!("--job {unknown}: one of {}", JOB_TYPES.join(", ")));
    }
    let at_once = at_once.map_or(Ok(AT_ONCE), |n| n.parse().ok().filter(|n| *n > 0).ok_or(format!("--jobs {n}: a number from 1")))?;
    let repo = repo_root_from(&std::env::current_dir().map_err(|e| e.to_string())?);
    let root = repo.join(entry_tests::ROOT);
    let mut cases = Vec::new();
    for job in JOB_TYPES.into_iter().filter(|job| jobs.is_empty() || jobs.contains(job)) {
        cases.extend(entry_tests::cases(&root, job)?);
    }
    let tested = entry_tests::run(&root, models, &cases, at_once, &|t| eprintln!("{}", line(t)));
    let file = repo.join(RESULTS);
    let mut results = read(&file)?;
    record(&mut results, &tested, &iso(now_ms())[..10]);
    let text = serde_json::to_string_pretty(&results).map_err(|e| e.to_string())?;
    std::fs::write(&file, format!("{text}\n")).map_err(|e| format!("{}: {e}", file.display()))?;
    let unanswered: Vec<Value> = tested
        .iter()
        .filter_map(|t| match &t.outcome {
            Outcome::Unanswered(why) => Some(json!({ "model": t.model, "job": t.case.job, "case": t.case.name, "why": why })),
            _ => None,
        })
        .collect();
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

/// Puts what was learned over what was known. A job type with a case that got no answer stays as it was.
fn record(results: &mut EntryResults, tested: &[Tested], today: &str) {
    let pairs: BTreeSet<(&String, &str)> = tested.iter().map(|t| (&t.model, t.case.job)).collect();
    for (model, job) in pairs {
        let of_job: Vec<&Tested> = tested.iter().filter(|t| t.model == *model && t.case.job == job).collect();
        if of_job.iter().any(|t| matches!(t.outcome, Outcome::Unanswered(_))) {
            continue;
        }
        let failed = of_job.iter().filter_map(|t| match &t.outcome {
            Outcome::Failed(why, _) => Some(format!("{}: {}", t.case.name, reason(why))),
            _ => None,
        });
        let result = results.entry(model.clone()).or_default();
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
    }
}
