//! A shrink-only list of recorded findings, shared by the checks that have one (`library_versions`, `hook_launcher`): a finding not on the list is
//! a violation, and so is an entry that no longer occurs, has no reason, or was added since HEAD.
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub struct Finding {
    pub key: String,
    pub message: String,
}

pub fn find(key: String, message: String) -> Finding {
    Finding { key, message }
}

pub fn read_json(path: &Path) -> Option<Json> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

pub fn entries(doc: &Json) -> Vec<(String, String)> {
    doc["known"].as_array().into_iter().flatten().filter_map(|e| Some((e["key"].as_str()?.to_string(), e["reason"].as_str().unwrap_or("").to_string()))).collect()
}

fn committed(root: &Path, file: &str) -> Option<Json> {
    let out = waits::output(std::process::Command::new("git").args(["show", &format!("HEAD:{file}")]).current_dir(root).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()), std::time::Duration::from_secs(300)).ok().filter(|o| o.status.success())?;
    serde_json::from_slice(&out.stdout).ok()
}

/// Rewrites `file` from the findings, keeping each reason it already has.
pub fn write(root: &Path, file: &str, note: &str, found: &[Finding]) -> usize {
    let reasons: BTreeMap<String, String> = entries(&read_json(&root.join(file)).unwrap_or(Json::Null)).into_iter().collect();
    let list: Vec<Json> = found.iter().map(|f| json!({ "key": f.key, "reason": reasons.get(&f.key).filter(|r| !r.is_empty()).cloned().unwrap_or_else(|| "recorded when the known file was created".to_string()) })).collect();
    let text = serde_json::to_string_pretty(&json!({ "version": 1, "note": note, "known": list })).unwrap_or_default();
    let _ = std::fs::write(root.join(file), text + "\n");
    list.len()
}

/// The violations (messages), and the JSON rows of every finding with whether it is known.
pub fn apply(root: &Path, file: &str, found: &[Finding]) -> (Vec<String>, Vec<Json>, usize, usize) {
    let known = entries(&read_json(&root.join(file)).unwrap_or(Json::Null));
    let keys: BTreeSet<&str> = known.iter().map(|(k, _)| k.as_str()).collect();
    let live: BTreeSet<&str> = found.iter().map(|f| f.key.as_str()).collect();
    let at_head: Option<BTreeSet<String>> = committed(root, file).map(|d| entries(&d).into_iter().map(|(k, _)| k).collect());
    let mut violations: Vec<String> = found.iter().filter(|f| !keys.contains(f.key.as_str())).map(|f| f.message.clone()).collect();
    for (key, reason) in &known {
        if !live.contains(key.as_str()) {
            violations.push(format!("{file}: `{key}` no longer occurs; remove the entry"));
        } else if reason.is_empty() {
            violations.push(format!("{file}: `{key}` has no reason"));
        } else if at_head.as_ref().is_some_and(|head| !head.contains(key)) {
            violations.push(format!("{file}: `{key}` is new since HEAD; the file only shrinks, fix the finding instead"));
        }
    }
    let rows = found.iter().map(|f| json!({ "key": f.key, "message": f.message, "known": keys.contains(f.key.as_str()) })).collect();
    let known_count = found.iter().filter(|f| keys.contains(f.key.as_str())).count();
    (violations, rows, known_count, known.len())
}
