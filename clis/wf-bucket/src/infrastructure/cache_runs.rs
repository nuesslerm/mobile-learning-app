//! The hand-off from the `wf` that ran the build-cache shim to the `wf test publish` that publishes the run: the shim leaves its stats
//! here when it stops, and the next publish attaches what finished in the last quarter hour to its bundle as `cache`, once.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const WINDOW_MS: i64 = 15 * 60 * 1000;
const KEEP: usize = 50;

/// Reads a current cache event from a standalone, timestamped or Nx-prefixed log line.
pub fn session_from_line(line: &str) -> Option<Value> {
    if !line.contains("cache.session.finished") {
        return None;
    }
    let start = line.find('{')?;
    let event: Value = serde_json::from_str(&line[start..]).ok()?;
    (event["msg"] == "cache.session.finished" && event["source"] == "ci-cache" && event["schemaVersion"] == 1).then_some(event)
}

/// Shared-cache stats from the current log or a historical bootstrap.
pub fn stats_from_line(line: &str) -> Option<Value> {
    if let Some((_, stats)) = line.split_once("wf: build cache ") {
        return serde_json::from_str(stats).ok();
    }
    let mut event = session_from_line(line)?;
    matches!(event["kind"].as_str(), Some("nx" | "shared")).then(|| event["store"].take()).filter(Value::is_object)
}

/// Beside the sealed secrets copy: `WF_CACHE_DIR`, else `$XDG_CACHE_HOME/wf`, else `~/.cache/wf`.
fn file() -> Option<PathBuf> {
    let base = std::env::var_os("WF_CACHE_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(|d| PathBuf::from(d).join("wf")))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/wf")))?;
    Some(base.join("build-cache-runs.jsonl"))
}

fn read(file: &Path) -> Vec<Value> {
    std::fs::read_to_string(file).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn write(file: &Path, runs: &[Value]) {
    let text: String = runs.iter().map(|r| format!("{r}\n")).collect();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, text);
}

/// A shim stopped with these stats (`blob_cache::Stats::to_json`). Best effort: a run never fails for want of a place to write.
pub(crate) fn record(stats: &Value) {
    let Some(file) = file() else { return };
    let mut runs = read(&file);
    runs.push(json!({ "finishedMs": wf_kit::time::now_ms(), "stats": stats }));
    write(&file, &runs[runs.len().saturating_sub(KEEP)..]);
}

/// The shim runs that finished in the quarter hour before `now_ms` and were not attached to a bundle yet.
pub fn pending(now_ms: i64) -> Vec<Value> {
    let Some(file) = file() else { return Vec::new() };
    read(&file).into_iter().filter(|r| r["finishedMs"].as_i64().is_some_and(|t| t > now_ms - WINDOW_MS && t <= now_ms)).collect()
}

/// The runs are in a published bundle: the next one does not carry them again.
pub fn consume(taken: &[Value]) {
    let Some(file) = file() else { return };
    if !taken.is_empty() {
        let mut runs = read(&file);
        runs.retain(|r| !taken.contains(r));
        write(&file, &runs);
    }
}

/// The `cache` block of a bundle: the runs' counters added up, `null` when no shim ran.
pub fn block(runs: &[Value]) -> Value {
    if runs.is_empty() {
        return Value::Null;
    }
    let sum = |key: &str| runs.iter().filter_map(|r| r["stats"][key].as_u64()).sum::<u64>();
    let mut block = json!({
        "runs": runs.len(), "hits": sum("hits"), "misses": sum("misses"), "puts": sum("puts"), "skipped": sum("skipped"), "quotaExceeded": sum("quotaExceeded"),
        "requests": sum("requests"), "bytes": sum("bytes"), "degraded": runs.iter().find_map(|r| r["stats"]["degraded"].as_str()),
        "latencyMs": { "get": latency(runs, "get"), "put": latency(runs, "put"), "exists": latency(runs, "exists") },
    });
    if let Some(split) = stores(runs) {
        block["stores"] = split;
    }
    block
}

/// Each store's counters added up over the runs that spanned a list of stores; its share is the last run's.
fn stores(runs: &[Value]) -> Option<Value> {
    let mut total = serde_json::Map::new();
    for run in runs {
        for (name, row) in run["stats"]["stores"].as_object().into_iter().flatten() {
            let entry = total.entry(name.clone()).or_insert_with(|| json!({}));
            for (field, value) in row.as_object().into_iter().flatten() {
                entry[field.as_str()] = match (field.as_str(), value.as_u64()) {
                    ("share", _) | (_, None) => value.clone(),
                    (_, Some(n)) => json!(entry[field.as_str()].as_u64().unwrap_or(0) + n),
                };
            }
        }
    }
    (!total.is_empty()).then_some(Value::Object(total))
}

/// One operation's timings over the runs: how many calls, their total and mean, and the slowest.
fn latency(runs: &[Value], op: &str) -> Value {
    let field = |r: &Value, key: &str| r["stats"]["latencyMs"][op][key].as_f64().unwrap_or(0.0);
    let n: u64 = runs.iter().filter_map(|r| r["stats"]["latencyMs"][op]["n"].as_u64()).sum();
    let sum: f64 = runs.iter().map(|r| field(r, "sumMs")).sum();
    let max = runs.iter().map(|r| field(r, "maxMs")).fold(0.0, f64::max);
    let round = |ms: f64| (ms * 10.0).round() / 10.0;
    let avg = if n == 0 { 0.0 } else { sum / n as f64 };
    json!({ "n": n, "sumMs": round(sum), "avgMs": round(avg), "maxMs": round(max) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_runs_over_a_list_of_stores_when_their_block_is_made_then_each_stores_counters_add_up_and_its_share_is_the_last() {
        // Given two runs that spanned R2 and B2, and one over a single store
        let run = |calls: u64, share: f64| json!({ "stats": { "hits": 1, "stores": { "r2:mla-sccache": { "share": share, "calls": calls, "bytesRead": 10 }, "b2:mla-sccache": { "share": 1.0 - share, "calls": 1, "bytesRead": 0 } } } });
        let single = json!({ "stats": { "hits": 1 } });

        // When the bundle's block is made
        let (split, alone) = (block(&[run(3, 0.9), run(4, 0.8)]), block(&[single]));

        // Then each store's calls and bytes are summed and its share is the later run's; a run of one store adds no split
        assert_eq!(split["stores"]["r2:mla-sccache"], json!({ "share": 0.8, "calls": 7, "bytesRead": 20 }));
        assert_eq!(split["stores"]["b2:mla-sccache"]["calls"], 2);
        assert!(alone.get("stores").is_none(), "{alone}");
    }
}
