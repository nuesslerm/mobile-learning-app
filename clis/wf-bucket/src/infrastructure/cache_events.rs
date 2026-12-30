//! `wf cache event <layer> <restore|save>`: one restore or save of a cache layer of a CI job, recorded in the CI database (`CI_CACHE_EVENT`), logged
//! (`cache.event`), counted (`ci.cache.events`, `ci.cache.problems`) and, when it failed, shouted: an `::error title=cache restore failed::` annotation and a
//! red line in the step summary. The actions run it after `actions/cache`, whose step is `continue-on-error` so a failed restore never fails the job; this
//! is where the failure stops being silent. It exits 0 whatever it finds.
use crate::infrastructure::ci_db::{self, CacheEvent};
use crate::infrastructure::ci_metrics::{self, Gauges};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use wf_kit::args::{Parsed, Positional, Spec};

pub const SPEC: Spec = Spec {
    values: &["outcome", "key", "matched-key", "hit", "match-kind", "size-bytes", "duration-ms", "started-ms", "reason", "stage", "shard"],
    variadic: &["path"],
    positional: Positional::Exactly(2),
    ..Spec::NONE
};

const OUTCOMES: [&str; 5] = ["ok", "miss", "timeout", "error", "skipped"];
const LAYERS: [&str; 6] = ["targets", "compiler", "packages", "bundler", "browsers", "references"];

/// The layer a caller's name belongs to (`packages-flow-tests` is the `packages` layer, its `flow-tests` the stage), `other` for a name no layer owns.
fn split_layer(name: &str) -> (String, String) {
    for layer in LAYERS {
        if name == layer {
            return (layer.to_string(), String::new());
        }
        if let Some(rest) = name.strip_prefix(&format!("{layer}-")) {
            return (layer.to_string(), rest.to_string());
        }
    }
    ("other".to_string(), name.to_string())
}

/// `core-tests-1of3` is the stage `core-tests` and the shard `1of3`; a name with no such tail is a stage with no shard.
fn split_stage(stage: &str) -> (String, String) {
    if let Some((head, tail)) = stage.rsplit_once('-') {
        if let Some((n, m)) = tail.split_once("of") {
            if !n.is_empty() && !m.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && m.bytes().all(|b| b.is_ascii_digit()) {
                return (head.to_string(), tail.to_string());
            }
        }
    }
    (stage.to_string(), String::new())
}

/// A workflow command's message: `%`, CR and LF escaped the way the runner reads them.
fn escaped(text: &str) -> String {
    text.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}

fn annotation(title: &str, layer: &str, key: &str, reason: &str) -> String {
    format!("::error title={title}::{}", escaped(&format!("layer={layer} key={} reason={reason}", if key.is_empty() { "none" } else { key })))
}

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_default()
}

fn append(path: &str, line: &str) {
    if path.is_empty() {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

fn number(p: &Parsed, name: &str) -> Option<i64> {
    p.val(name).and_then(|v| v.trim().parse().ok())
}

fn nonempty(p: &Parsed, name: &str) -> Option<String> {
    p.val(name).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

fn usage(error: &str) -> Option<i32> {
    println!("{}", json!({ "ok": false, "error": error, "next": "wf cache event <layer> <restore|save> --outcome <ok|miss|timeout|error|skipped> [--key K] [--matched-key M] [--reason TEXT]" }));
    Some(1)
}

pub fn run(args: &[String]) -> Option<i32> {
    match record(args) {
        Ok(out) => {
            println!("{out}");
            Some(0)
        }
        Err(code) => code,
    }
}

/// Records the event the arguments describe and returns the JSON `run` prints; `Err` is the exit of a command line that could not be read.
pub(crate) fn record(args: &[String]) -> Result<Value, Option<i32>> {
    let parsed = wf_kit::args::parse_spec(args, &SPEC).ok_or(None)?;
    let (name, phase) = (parsed.positional[0].as_str(), parsed.positional[1].as_str());
    if !["restore", "save"].contains(&phase) {
        return Err(usage(&format!("the phase is restore or save, not {phase}")));
    }
    let Some(outcome) = nonempty(&parsed, "outcome") else { return Err(usage("--outcome is required")) };
    if !OUTCOMES.contains(&outcome.as_str()) {
        return Err(usage(&format!("the outcome is one of {}, not {outcome}", OUTCOMES.join(", "))));
    }
    let (layer, tail) = split_layer(name);
    let stage_name = nonempty(&parsed, "stage").unwrap_or(tail);
    let (stage, mut shard) = split_stage(&stage_name);
    if let Some(given) = nonempty(&parsed, "shard") {
        shard = given;
    }
    let (key, matched) = (nonempty(&parsed, "key"), nonempty(&parsed, "matched-key"));
    let hit = parsed.val("hit").is_some_and(|h| h == "true");
    let kind = nonempty(&parsed, "match-kind").unwrap_or_else(|| if phase == "save" { "none" } else if hit { "exact" } else if matched.is_some() { "restore-key" } else { "none" }.to_string());
    let duration = number(&parsed, "duration-ms").or_else(|| number(&parsed, "started-ms").map(|t| (wf_kit::time::now_ms() as i64 - t).max(0)));
    let mut reason = nonempty(&parsed, "reason");
    let paths: Vec<PathBuf> = parsed.values("path").into_iter().map(PathBuf::from).filter(|p| p.exists()).collect();
    let size = number(&parsed, "size-bytes").or_else(|| (!paths.is_empty()).then(|| paths.iter().map(|p| size_of(p)).sum::<u64>() as i64)).filter(|b| *b > 0);

    if outcome == "timeout" && reason.is_none() {
        reason = Some("the cache step was cancelled before it finished (its time limit)".to_string());
    }
    if outcome == "error" && reason.is_none() {
        reason = Some("the cache step failed and wrote no message (see its log)".to_string());
    }

    let event = CacheEvent {
        run: env("GITHUB_RUN_ID"),
        ts: wf_kit::time::now_ms() as i64,
        attempt: env("GITHUB_RUN_ATTEMPT"),
        workflow: env("GITHUB_WORKFLOW"),
        job: env("GITHUB_JOB"),
        stage,
        shard,
        layer: layer.clone(),
        phase: phase.to_string(),
        key_requested: key.clone(),
        key_matched: matched.clone(),
        match_kind: kind,
        size_bytes: size,
        duration_ms: duration,
        outcome: outcome.clone(),
        reason: reason.clone(),
        entries: None,
        db_rows: None,
        wal_bytes: None,
    };
    let recorded = match ci_db::record_cache_events_local(std::slice::from_ref(&event)) {
        Ok(recorded) => recorded,
        Err(why) => {
            eprintln!("wf: cache event not recorded: {why}");
            false
        }
    };

    let failed = matches!(outcome.as_str(), "timeout" | "error");
    let problem = failed.then(|| format!("{phase}-{outcome}"));
    let why = reason.clone().unwrap_or_default();
    let shown_key = key.clone().or_else(|| matched.clone()).unwrap_or_default();
    let note = failed.then(|| annotation(&format!("cache {phase} failed"), &layer, &shown_key, &why));
    if let Some(note) = &note {
        println!("{note}");
        append(&env("GITHUB_STEP_SUMMARY"), &format!("- 🔴 {phase} failed: **{layer}** ({}) {why}; key `{}`", env("GITHUB_JOB"), if shown_key.is_empty() { "none" } else { &shown_key }));
    }

    let fields = [
        ("layer", layer.clone()),
        ("phase", phase.to_string()),
        ("outcome", outcome.clone()),
        ("match_kind", event.match_kind.clone()),
        ("key", key.clone().unwrap_or_default()),
        ("matched_key", matched.clone().unwrap_or_default()),
        ("stage", event.stage.clone()),
        ("shard", event.shard.clone()),
        ("size_bytes", size.map_or(String::new(), |n| n.to_string())),
        ("duration_ms", duration.map_or(String::new(), |n| n.to_string())),
        ("reason", why.clone()),
    ];
    ci_metrics::event(if failed { "warn" } else { "info" }, "cache.event", &fields);

    let mut gauges = Gauges::new();
    gauges.set("ci.cache.events", &layer, &format!("{phase}-{outcome}"), 1.0);
    if let Some(problem) = &problem {
        gauges.set("ci.cache.problems", &layer, problem, 1.0);
    }
    if let Some(ms) = duration {
        gauges.set("ci.cache.step_seconds", &layer, phase, ms as f64 / 1000.0);
    }
    gauges.send();

    Ok(json!({ "ok": true, "recorded": recorded, "layer": layer, "phase": phase, "outcome": outcome, "reason": reason, "problem": problem, "annotation": note, "event": event_json(&event) }))
}

fn event_json(e: &CacheEvent) -> Value {
    json!({
        "run": e.run, "attempt": e.attempt, "workflow": e.workflow, "job": e.job, "stage": e.stage, "shard": e.shard, "layer": e.layer, "phase": e.phase,
        "keyRequested": e.key_requested, "keyMatched": e.key_matched, "matchKind": e.match_kind, "sizeBytes": e.size_bytes, "durationMs": e.duration_ms,
        "outcome": e.outcome, "reason": e.reason,
    })
}

/// The bytes under a file or a directory.
fn size_of(path: &Path) -> u64 {
    match std::fs::read_dir(path) {
        Ok(entries) => entries.flatten().map(|e| size_of(&e.path())).sum(),
        Err(_) => std::fs::symlink_metadata(path).map_or(0, |m| m.len()),
    }
}
