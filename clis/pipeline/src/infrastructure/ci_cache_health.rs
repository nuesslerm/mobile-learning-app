//! `wf ci cache-health` and the "Cache health" section of the CI comment: what the cache layers said about themselves in the run's
//! job logs (cache session records and historical cache events), judged. A degraded cache, a refused required write, writes the
//! store acknowledged but does not hold, a stage the push gate seeded that replayed nothing, drift and a slow pnpm save are problems;
//! the command exits 1 on any, so the report job that runs it goes red. Alert rules for the same signals: `docs/runbooks/cache-health-alerts.md`.
use crate::infrastructure::ci_comment::{cell, list_jobs, log_lines, cached_log, is_meta, text, var, Env};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use wf_bucket::cache_runs;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { flags: &["json"], positional: Positional::None, ..Spec::NONE };

/// A pnpm save takes seconds when the store is small and minutes when it is packed for nothing; past this it is a problem.
const SLOW_PNPM_SAVE_SECONDS: f64 = 60.0;

/// The stages the pre-push gate runs and seeds for a push to dev (`pushed.rs`): CI should replay every task of them.
const LEGACY_GATE_STAGES: &[&str] = &["typecheck-lint-unit-tests", "flow-tests", "integration-tests", "browser-e2e-tests", "cli-e2e-tests"];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Finding {
    pub kind: &'static str,
    pub job: String,
    pub detail: String,
}

#[derive(Debug, Default)]
pub(crate) struct Health {
    pub findings: Vec<Finding>,
    pub notes: Vec<String>,
    /// Why the shared build cache was off, with the jobs it was off in.
    pub shim: BTreeMap<String, BTreeSet<String>>,
    pub stages: Vec<(String, String, u64, u64)>,
    pub events: usize,
    pub unreadable: usize,
}

/// The `key=value` pairs of one logfmt line, a quoted value unescaped.
pub(crate) fn fields(line: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut rest = line;
    while let Some((key, after)) = rest.split_once('=') {
        let key = key.rsplit(' ').next().unwrap_or(key);
        let (value, tail) = if let Some(quoted) = after.strip_prefix('"') {
            let (mut value, mut escaped, mut end) = (String::new(), false, quoted.len());
            for (i, c) in quoted.char_indices() {
                match (escaped, c) {
                    (true, c) => {
                        value.push(c);
                        escaped = false;
                    }
                    (false, '\\') => escaped = true,
                    (false, '"') => {
                        end = i + 1;
                        break;
                    }
                    (false, c) => value.push(c),
                }
            }
            (value, &quoted[end.min(quoted.len())..])
        } else {
            let (value, tail) = after.split_once(' ').unwrap_or((after, ""));
            (value.to_string(), tail)
        };
        out.insert(key.to_string(), value);
        rest = tail;
    }
    out
}

fn number(f: &BTreeMap<String, String>, key: &str) -> f64 {
    f.get(key).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

pub(crate) fn get<'a>(f: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    f.get(key).map_or("", String::as_str)
}

/// Judges the run: `logs` is (job name, log text) of every finished job; `gate` is whether this run is a push to dev, whose stages the
/// pre-push gate has already seeded.
pub(crate) fn assess(logs: &[(String, String)], gate: bool) -> Health {
    let mut health = Health::default();
    let mut found: BTreeMap<(&'static str, String), String> = BTreeMap::new();
    let mut flag = |kind: &'static str, job: &str, detail: String| {
        found.entry((kind, job.to_string())).or_insert(detail);
    };
    let mut shim: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut stages: BTreeMap<(String, String), (u64, u64, bool)> = BTreeMap::new();
    // The workspace root's tasks hash every npm package under the name the runner's node_modules hoists it by, so a gate on another install
    // never seeds the hash CI computes; they are no evidence that the gate's seeding failed.
    let mut root_ran: BTreeMap<&str, u64> = BTreeMap::new();
    for (job, log) in logs {
        let root_tasks = crate::infrastructure::nx_ledger::from_log(log).iter().filter(|t| t.outcome == "ran" && t.task.starts_with(&format!("{}:", crate::infrastructure::test_plan::ROOT))).count() as u64;
        root_ran.insert(job, root_tasks);
        for line in log_lines(log) {
            let mut session = cache_runs::session_from_line(&line);
            let stats = session.as_mut().map(|event| event["store"].take()).or_else(|| cache_runs::stats_from_line(&line));
            if let Some(v) = stats {
                health.events += 1;
                let kind = session.as_ref().and_then(|event| event["kind"].as_str()).unwrap_or("the build cache");
                let degraded = v["degraded"].as_str();
                if let Some(why) = degraded {
                    flag("degraded", job, format!("{kind} went cold ({why})"));
                }
                let (dropped, quota) = (v["droppedPuts"].as_u64().unwrap_or(0), v["quotaExceeded"].as_u64().unwrap_or(0));
                let compiler_errors = session.as_ref().and_then(|event| event["compiler"]["writeErrors"].as_u64()).unwrap_or(0);
                if quota > 0 {
                    flag("rejected-write", job, format!("{quota} cache write(s) refused: the tenancy's Object Storage is full"));
                } else if dropped > 0 {
                    flag("rejected-write", job, format!("{dropped} cache write(s) wanted and not stored"));
                } else if compiler_errors > 0 {
                    flag("rejected-write", job, format!("{compiler_errors} compiler cache write error(s)"));
                }
                let checked = v["seeded"]["checked"].as_u64().unwrap_or(0);
                let present = v["seeded"]["present"].as_u64().unwrap_or(checked);
                if present < checked {
                    flag("seeded-lost", job, format!("{kind} seeded {present} of {checked}: the store acknowledged writes it does not hold"));
                }
                let webdav_failures = session.as_ref().and_then(|event| event["webdav"]["failures"].as_u64()).unwrap_or(0);
                if webdav_failures > 0 {
                    flag("degraded", job, format!("{kind} WebDAV refused {webdav_failures} cache request(s)"));
                } else if session.as_ref().is_some_and(|event| event["outcome"] == "error")
                    && degraded.is_none() && dropped == 0 && quota == 0 && compiler_errors == 0 && present >= checked
                {
                    let reason = v["lastFailure"]["class"].as_str()
                        .or_else(|| session.as_ref().and_then(|event| event["reason"].as_str())).unwrap_or("no cause recorded");
                    flag("cache-session-error", job, format!("{kind} cache session failed ({reason})"));
                }
                continue;
            }
            if !line.contains("source=ci-cache") {
                continue;
            }
            health.events += 1;
            let f = fields(&line);
            let kind = get(&f, "kind");
            match get(&f, "msg") {
                "cache.run" => {
                    if get(&f, "degraded") != "no" && !get(&f, "degraded").is_empty() {
                        flag("degraded", job, format!("{kind} went cold ({})", get(&f, "degraded")));
                    }
                    let (checked, present) = (number(&f, "seeded_checked"), number(&f, "seeded_present"));
                    if present < checked {
                        flag("seeded-lost", job, format!("{kind} seeded {present} of {checked}: the store acknowledged writes it does not hold"));
                    }
                }
                "cache.put.dropped" => {
                    let class = get(&f, "error_class");
                    let status = get(&f, "error_status");
                    flag("rejected-write", job, format!("{} {kind} write(s) wanted and not stored{}", get(&f, "dropped"), if class.is_empty() { String::new() } else { format!(" ({class}{})", if status.is_empty() { String::new() } else { format!(" HTTP {status}") }) }));
                }
                "cache.save" | "cache.restore" => {
                    let class = get(&f, "error_class");
                    if matches!(class, "unreachable" | "credential") {
                        flag("degraded", job, format!("{kind} {} met a store that is {class}", get(&f, "verb")));
                    }
                    if get(&f, "verb") == "save" && get(&f, "done") == "false" && (matches!(class, "rejected" | "quota-exceeded") || get(&f, "reason").contains("Object Storage is full")) {
                        flag("rejected-write", job, format!("the {kind} save was refused ({})", if class.is_empty() { "storage full" } else { class }));
                    }
                    let seconds = number(&f, "seconds");
                    if kind == "pnpm" && get(&f, "verb") == "save" && seconds > SLOW_PNPM_SAVE_SECONDS {
                        flag("pnpm-save-slow", job, format!("the pnpm save took {seconds:.0} s (limit {SLOW_PNPM_SAVE_SECONDS:.0} s)"));
                    }
                }
                "cache.event" => {
                    let (layer, phase, outcome) = (get(&f, "layer"), get(&f, "phase"), get(&f, "outcome"));
                    let why = if get(&f, "reason").is_empty() { "no reason recorded" } else { get(&f, "reason") };
                    if let Some((kind, detail)) = event_finding(layer, phase, outcome, why) {
                        flag(kind, job, detail);
                    }
                }
                "nx.stage.summary" => {
                    let (ran, replayed) = (number(&f, "ran") as u64, number(&f, "replayed") as u64);
                    let (stage, lane) = (get(&f, "stage"), get(&f, "lane"));
                    let (label, seed_expected) = if lane.is_empty() {
                        (stage, LEGACY_GATE_STAGES.contains(&stage))
                    } else {
                        (lane, get(&f, "seed_expected") == "true")
                    };
                    let total = stages.entry((job.clone(), label.to_string())).or_default();
                    total.0 += ran;
                    total.1 += replayed;
                    total.2 |= seed_expected;
                }
                "drift.report" if number(&f, "drifted") > 0.0 => {
                    flag("drift", job, format!("{} of {} task(s) hashed differently ({})", get(&f, "drifted"), get(&f, "compared"), get(&f, "causes")));
                }
                "cache.shim.disabled" => {
                    shim.entry(get(&f, "reason").to_string()).or_default().insert(job.clone());
                }
                _ => {}
            }
        }
    }
    for ((job, stage), (ran, replayed, seed_expected)) in stages {
        health.stages.push((job.clone(), stage.clone(), replayed, ran + replayed));
        if gate && seed_expected && replayed == 0 && ran > root_ran.get(job.as_str()).copied().unwrap_or(0) {
            flag("replayed-nothing", &job, format!("{stage} ran {ran} task(s) and replayed none, though the push gate seeded it"));
        }
    }
    health.findings = found.into_iter().map(|((kind, job), detail)| Finding { kind, job, detail }).collect();
    health.shim = shim;
    health
}

/// The finding a restore or save event names, if it failed.
fn event_finding(layer: &str, phase: &str, outcome: &str, why: &str) -> Option<(&'static str, String)> {
    let word = if outcome == "timeout" { "timed out" } else { "failed" };
    match (phase, outcome) {
        ("restore", "error" | "timeout") => Some(("degraded", format!("the {layer} restore {word} ({why}): the job ran on a cold cache"))),
        ("save", "error" | "timeout") => Some(("rejected-write", format!("the {layer} save {word} ({why})"))),
        _ => None,
    }
}

/// The health a finished run's stored cache events and Nx outcomes say (a stored run has no logs): the findings the `cache.event` lines of a log give, and the
/// replay as `(job, ran, replayed)`.
pub(crate) fn assess_events(events: &[wf_bucket::ci_db::CacheEvent], replay: &[(String, u64, u64)]) -> Health {
    let mut found: BTreeMap<(&'static str, String), String> = BTreeMap::new();
    for e in events {
        let job = if e.shard.is_empty() { e.job.clone() } else { format!("{} ({})", e.job, e.shard) };
        let why = e.reason.as_deref().filter(|r| !r.is_empty()).unwrap_or("no reason recorded");
        if let Some((kind, detail)) = event_finding(&e.layer, &e.phase, &e.outcome, why) {
            found.entry((kind, job)).or_insert(detail);
        }
    }
    Health {
        findings: found.into_iter().map(|((kind, job), detail)| Finding { kind, job, detail }).collect(),
        stages: replay.iter().map(|(job, ran, replayed)| (job.clone(), String::new(), *replayed, ran + replayed)).collect(),
        events: events.len(),
        ..Health::default()
    }
}

fn ledger_metrics(file: &std::path::Path, run: &str, job: &str, health: &mut Health) -> Result<(), String> {
    const STEP_SECONDS: &str = "ci.cache.step_seconds";
    let wanted = |metric: &str, scope: &str, name: &str| {
        matches!(metric, "ci.cache.degraded" | "ci.cache.seeded" | "ci.nx.tasks")
            || (metric == "ci.cache.requests" && name == "dropped-put")
            || (metric == STEP_SECONDS && scope == "pnpm" && name == "save")
    };
    // the slowest save of a run counts once, every other reading adds up
    let mut grouped: BTreeMap<(String, String, String), f64> = BTreeMap::new();
    for reading in wf_bucket::ci_db::metrics_of_run(file, run)?.into_iter().filter(|r| wanted(&r.metric, &r.scope, &r.name)) {
        let slowest = reading.metric == STEP_SECONDS;
        grouped.entry((reading.metric, reading.scope, reading.name)).and_modify(|v| *v = if slowest { v.max(reading.value) } else { *v + reading.value }).or_insert(reading.value);
    }
    let rows = grouped.into_iter().map(|((metric, scope, name), value)| (metric, scope, name, value));
    let mut stages: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut seeded: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut flag = |kind, detail| health.findings.push(Finding { kind, job: job.to_string(), detail });
    for (metric, scope, name, value) in rows {
        health.events += 1;
        match (metric.as_str(), name.as_str()) {
            ("ci.cache.degraded", reason) if value > 0.0 => flag("degraded", format!("{scope} went cold ({reason})")),
            ("ci.cache.requests", "dropped-put") if value > 0.0 => flag("rejected-write", format!("{value} {scope} write(s) wanted and not stored")),
            ("ci.cache.step_seconds", "save") if value > SLOW_PNPM_SAVE_SECONDS => flag("pnpm-save-slow", format!("the pnpm save took {value:.0} s (limit {SLOW_PNPM_SAVE_SECONDS:.0} s)")),
            ("ci.cache.seeded", "checked") => seeded.entry(scope).or_default().0 = value,
            ("ci.cache.seeded", "present") => seeded.entry(scope).or_default().1 = value,
            ("ci.nx.tasks", "ran") => stages.entry(scope).or_default().0 = value as u64,
            ("ci.nx.tasks", "hit") => stages.entry(scope).or_default().1 = value as u64,
            _ => {}
        }
    }
    for (layer, (checked, present)) in seeded {
        if present < checked {
            flag("seeded-lost", format!("{layer} seeded {present} of {checked}: the store acknowledged writes it does not hold"));
        }
    }
    health.stages.extend(stages.into_iter().map(|(stage, (ran, hit))| (job.to_string(), stage, hit, ran + hit)));
    Ok(())
}

fn from_ledgers(reason: &str) -> Option<Health> {
    let run = var("GITHUB_RUN_ID")?;
    let attempt = var("GITHUB_RUN_ATTEMPT").unwrap_or_else(|| "1".to_string());
    let mut health = Health::default();
    health.notes.push(format!("GitHub job logs were unavailable ({reason}). This partial verdict uses published job ledgers."));
    for (job, file) in crate::infrastructure::ci_telemetry::ledger_files() {
        let read = || {
            let mut events = wf_bucket::ci_db::cache_events_of(&file, Some(&run))?;
            events.retain(|event| event.attempt == attempt || (attempt == "1" && event.attempt.is_empty()));
            let mut job_health = assess_events(&events, &[]);
            // Older metric rows identify the run but cannot distinguish rerun attempts.
            if attempt == "1" {
                ledger_metrics(&file, &run, &job, &mut job_health)?;
            }
            Ok::<_, String>(job_health)
        };
        match read() {
            Ok(job_health) => {
                health.events += job_health.events;
                health.findings.extend(job_health.findings);
                health.stages.extend(job_health.stages);
            }
            Err(error) => {
                health.unreadable += 1;
                health.notes.push(format!("Could not read the published ledger of {job}: {error}"));
            }
        }
    }
    health.findings.sort();
    health.findings.dedup();
    (health.events > 0).then_some(health)
}

/// A detail with its numbers masked, so findings that differ only in a count are one kind of problem.
fn masked(detail: &str) -> String {
    let mut out = String::new();
    let mut digits = false;
    for c in detail.chars() {
        if c.is_ascii_digit() {
            if !digits {
                out.push('#');
            }
            digits = true;
        } else {
            digits = false;
            out.push(c);
        }
    }
    out
}

/// One row per kind with the number of jobs it hit; a job whose detail differs from the others' is the exception and keeps its own row.
fn problem_rows(findings: &[Finding]) -> (usize, String) {
    let mut kinds: BTreeMap<&str, Vec<&Finding>> = BTreeMap::new();
    for f in findings {
        kinds.entry(f.kind).or_default().push(f);
    }
    let (mut rows, mut out) = (0, String::new());
    for (kind, group) in kinds {
        let mut by_detail: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
        for f in &group {
            by_detail.entry(masked(&f.detail)).or_default().push(f);
        }
        let modal = by_detail.iter().max_by_key(|(_, v)| v.len()).map(|(k, _)| k.clone()).unwrap_or_default();
        for (key, items) in &by_detail {
            let (first, n) = (items[0], items.len());
            let who = if n == 1 { cell(&first.job) } else { format!("{n} jobs") };
            let who = if *key != modal && group.len() > n { format!("{} (the exception)", cell(&first.job)) } else { who };
            out.push_str(&format!("| {kind} | {who} | {} |\n", cell(&first.detail)));
            rows += 1;
        }
    }
    (rows, out)
}

/// The comment's section; nothing when the logs held no cache event and nothing is wrong.
pub(crate) fn section(health: &Health) -> String {
    if health.events == 0 && health.findings.is_empty() && health.notes.is_empty() && health.shim.is_empty() {
        return String::new();
    }
    let mut out = format!("\n{}\n\n", crate::ci_skeleton::CACHE_HEALTH);
    if health.findings.is_empty() {
        let replayed: u64 = health.stages.iter().map(|s| s.2).sum();
        let total: u64 = health.stages.iter().map(|s| s.3).sum();
        out.push_str(&format!("🟢 Healthy: no degraded layer, no refused write, no lost entry{}.\n", if total > 0 { format!("; Nx replayed {replayed} of {total} task(s)") } else { String::new() }));
    } else {
        let (rows, table) = problem_rows(&health.findings);
        out.push_str(&format!("🔴 **{rows} problem(s)**, the report job turns red\n\n| Problem | Job | Detail |\n|---|---|---|\n{table}"));
    }
    for (reason, jobs) in &health.shim {
        let n = jobs.len();
        out.push_str(&format!("\n*The shared build cache is off (WF_BLOB_CACHE=off) in {n} job{}: {}; its layers ran cold.*\n", if n == 1 { "" } else { "s" }, cell(reason)));
    }
    for note in &health.notes {
        out.push_str(&format!("\n⚠️ {}\n", cell(note)));
    }
    out
}

/// Whether the stages of this run were seeded by the push gate, so CI should replay them: a push to dev, unless `WF_CI_PUSH_GATE=off` (the pre-push hook runs no stage).
pub(crate) fn seeded(env: &Env) -> bool {
    is_push_to_dev(env) && var("WF_CI_PUSH_GATE").is_none_or(|v| v != "off")
}

pub(crate) fn is_push_to_dev(env: &Env) -> bool {
    var("GITHUB_EVENT_NAME").is_some_and(|e| e == "push") && env.branch == "dev"
}

/// `wf ci cache-health [--json]`: prints the verdict as one JSON object and exits 1 when a problem was found and 0 (`ok` null, with the reason) when the run could not be read.
pub fn run(args: &[String]) -> Option<i32> {
    parse_spec(args, &SPEC)?;
    let verdict = Env::read().and_then(|env| {
        let jobs = list_jobs(&env)?;
        let judged: Vec<&Value> = jobs.iter().filter(|j| matches!(j["conclusion"].as_str(), Some("success" | "failure" | "timed_out")) && !is_meta(j)).collect();
        let logs: Vec<(String, String)> = judged.iter().filter_map(|j| Some((text(j, "name"), cached_log(&env, j).ok()?))).collect();
        let gate = is_push_to_dev(&env);
        let mut health = assess(&logs, seeded(&env));
        health.unreadable = judged.len() - logs.len();
        for (reason, jobs) in std::mem::take(&mut health.shim) {
            health.notes.push(format!("The shared build cache was disabled in {} job(s): {reason}; every layer ran cold.", jobs.len()));
        }
        if health.unreadable > 0 {
            health.notes.push(format!("{} of {} job log(s) could not be read; their cache events are not judged.", health.unreadable, judged.len()));
        }
        if gate && health.events == 0 {
            health.notes.push("No cache event in any readable job log of a push to dev; the cache health could not be judged.".to_string());
        }
        Ok(health)
    });
    let ledger_health = match &verdict {
        Err(reason) => from_ledgers(reason),
        Ok(health) if health.events == 0 && health.unreadable > 0 => from_ledgers("no cache events in the available job logs"),
        _ => None,
    };
    let partial = ledger_health.is_some();
    let verdict = ledger_health.map(Ok).unwrap_or(verdict);
    match verdict {
        Ok(health) => {
            let findings: Vec<Value> = health.findings.iter().map(|f| json!({ "kind": f.kind, "job": f.job, "detail": f.detail })).collect();
            let stages: Vec<Value> = health.stages.iter().map(|(job, stage, replayed, total)| json!({ "job": job, "stage": stage, "replayed": replayed, "tasks": total })).collect();
            let ok = if partial && findings.is_empty() { Value::Null } else { json!(findings.is_empty()) };
            let mut report = json!({ "ok": ok, "events": health.events, "unreadable": health.unreadable, "findings": findings, "notes": health.notes, "stages": stages });
            if partial {
                report["source"] = json!("job-ledgers");
            }
            println!("{report}");
            for f in &health.findings {
                wf_kit::wf_err!("wf ci cache-health: {} in {}: {}", f.kind, f.job, f.detail);
            }
            Some(i32::from(!health.findings.is_empty()))
        }
        Err(reason) => {
            wf_kit::wf_err!("wf ci cache-health: the verdict could not be computed, not failing the run: {reason}");
            println!("{}", json!({ "ok": null, "reason": reason }));
            Some(0)
        }
    }
}
