//! No arbitrary waits (`wf check --waits`, issue 128): a sleep, a timer promise or a literal test timeout stands in for "probably done by now";
//! code waits for the event itself, and a deadline is named only through the shared helpers (`libraries/waits`: rust, ts, sh). Sites that exist
//! today are recorded in `data/waits-known.json`, keyed by file, kind and ordinal, so a file may only lose sites. Read from the tree, no toolchain.
use crate::infrastructure::known::{self, find, Finding};
use regex::Regex;
use serde_json::{json, Value as Json};
use std::path::Path;
use std::process::{Command, Stdio};

pub const KNOWN: &str = "clis/pipeline/data/waits-known.json";

/// The helpers, the only files where a timer may stand in for an event, and this check with its own patterns.
const HELPERS: [&str; 3] = ["libraries/waits/", "clis/pipeline-architecture/src/infrastructure/waits.rs", "clis/pipeline/tests/flow/waits.rs"];
/// A generated or minified bundle's line, not code anyone writes.
pub(crate) const MINIFIED_LINE: usize = 1000;
pub(crate) const SKIP_DIRS: [&str; 4] = ["references/", "registry/", ".context/", "node_modules/"];

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Lang {
    Rust,
    Ts,
    Lua,
    Shell,
}

struct Rule {
    kind: &'static str,
    lang: &'static [Lang],
    tests_only: bool,
    pattern: Regex,
    fix: &'static str,
}

fn rules() -> Vec<Rule> {
    let rule = |kind, lang, tests_only, pattern: &str, fix| Rule { kind, lang, tests_only, pattern: Regex::new(pattern).expect("waits rule"), fix };
    vec![
        rule("sleep", &[Lang::Rust], false, r"\b(thread|time)::sleep(_until)?\s*\(|\bsleep(_until)?\s*\(\s*(std::time::)?Duration::", "wait for the event: waits::wait_until (a child's exit: its try_wait) or waits::retry; a duration that is the behaviour itself (input timing, a frame rate, a simulated latency) is waits::pace"),
        rule("timer-promise", &[Lang::Ts], false, r"new Promise\b.*\bsetTimeout\s*\(|\bsetTimeout\s*\(\s*(resolve|r|res|done)\b|\bwaitForTimeout\s*\(", "wait for the event: waitUntil or retry from @lib/waits; a duration that is the behaviour itself is pace"),
        rule("test-timer", &[Lang::Ts], true, r"\bsetTimeout\s*\(|\bsetInterval\s*\(|\bsleep\s*\(", "wait for the event: waitUntil from @lib/waits, or a gate the test opens"),
        rule("test-timeout", &[Lang::Ts], true, r"^\s*\}\s*,\s*[0-9][0-9_]*\s*\)\s*;?\s*$|\b(testTimeout|hookTimeout|teardownTimeout)\s*:\s*[1-9]|\{\s*timeout\s*:\s*[0-9][0-9_]*\s*\}\s*,", "drop the timeout: each wait inside the test bounds itself"),
        rule("sleep", &[Lang::Lua], false, r#"os\.execute\s*\(\s*["']sleep\b|\bsleep\s*\(\s*[0-9]"#, "wait for the element or event the pause stood for (assert_visible, a wait verb with a deadline)"),
        rule("sleep", &[Lang::Shell], false, r"(^\s*|[;&|(]\s*|\bthen\s+|\bdo\s+|run:\s*)sleep\s+[0-9$]", "wait for the event: `source libraries/waits/sh/wait.sh`, then waits_until (a probe) or waits_retry (an operation with a backoff)"),
    ]
}

pub(crate) fn lang_of(path: &str) -> Option<Lang> {
    let ext = path.rsplit_once('.').map(|(_, e)| e)?;
    match ext {
        "rs" => Some(Lang::Rust),
        "ts" | "tsx" | "js" | "mjs" | "cjs" | "jsx" => Some(Lang::Ts),
        "lua" => Some(Lang::Lua),
        "sh" | "bash" | "yml" | "yaml" => Some(Lang::Shell),
        _ => None,
    }
}

pub(crate) fn is_test(path: &str) -> bool {
    path.contains("/tests/") || path.starts_with("tests/") || path.contains("/__tests__/") || path.contains("/testing/") || path.contains(".test.") || path.contains(".spec.") || path.contains("vitest") || path.contains("playwright.config") || path.contains("/e2e/")
}

fn is_vitest_config(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    (name.starts_with("vitest") && name.contains(".config.")) || name.starts_with("vitest.feature.") || name == "flowTestConfig.ts"
}

pub(crate) fn is_comment(line: &str, lang: Lang) -> bool {
    let t = line.trim_start();
    match lang {
        Lang::Rust | Lang::Ts => t.starts_with("//") || t.starts_with("/*") || t.starts_with('*'),
        Lang::Lua => t.starts_with("--"),
        Lang::Shell => t.starts_with('#'),
    }
}

pub(crate) fn files(root: &Path) -> Vec<String> {
    let out = Command::new("git").args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).current_dir(root).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let Some(out) = out.ok().filter(|o| o.status.success()) else { return Vec::new() };
    let mut list: Vec<String> = out.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).filter(|p| !SKIP_DIRS.iter().any(|d| p.starts_with(d) || p.contains(&format!("/{d}"))) && !HELPERS.iter().any(|h| p.starts_with(h))).collect();
    list.sort();
    list.dedup();
    list
}

fn gather(root: &Path) -> (Vec<Finding>, usize) {
    let rules = rules();
    let test_block = Regex::new(r"\btest\s*:\s*\{").expect("vitest test block");
    let mut found = Vec::new();
    let paths = files(root);
    for path in &paths {
        let Some(lang) = lang_of(path) else { continue };
        let applicable: Vec<&Rule> = rules.iter().filter(|r| r.lang.contains(&lang) && (!r.tests_only || is_test(path))).collect();
        if applicable.is_empty() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        if is_vitest_config(path) && test_block.is_match(&text) && !(text.contains("testTimeout: 0") && text.contains("hookTimeout: 0")) {
            found.push(find(format!("{path}|vitest-config#1"), format!("{path}: a vitest config without `testTimeout: 0, hookTimeout: 0` keeps vitest's own wall-clock timeouts; set both to 0, each wait inside a test bounds itself")));
        }
        let mut ordinal: std::collections::BTreeMap<&str, usize> = Default::default();
        for (n, line) in text.lines().enumerate() {
            if is_comment(line, lang) || line.len() > MINIFIED_LINE {
                continue;
            }
            if let Some(rule) = applicable.iter().find(|r| r.pattern.is_match(line)) {
                let k = ordinal.entry(rule.kind).or_default();
                *k += 1;
                found.push(find(format!("{path}|{}#{k}", rule.kind), format!("{path}:{}: arbitrary wait ({}): {}; {}", n + 1, rule.kind, line.trim(), rule.fix)));
            }
        }
    }
    (found, paths.len())
}

/// Rewrites the known file from the current findings, keeping each reason it already has.
pub fn write_known(root: &Path) -> usize {
    let (found, _) = gather(root);
    let note = "Arbitrary waits that exist today (`wf check --waits`, issue 128). The file only shrinks: an entry that no longer occurs must be removed, and an entry added since HEAD fails the check. A key is file|kind#ordinal, so a file may lose sites but never gain one. `wf check --waits --write-known` rewrites it from the current findings.";
    if let Some(dir) = root.join(KNOWN).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    known::write(root, KNOWN, note, &found)
}

pub fn check(root: &Path) -> Report {
    let (found, scanned) = gather(root);
    let (violations, rows, known_count, baseline) = known::apply(root, KNOWN, &found);
    let rows: Vec<Json> = rows.into_iter().filter(|r| r["known"] == json!(false)).collect();
    let json = json!({ "scanned": scanned, "findingsTotal": found.len(), "known": known_count, "baseline": baseline, "new": violations.len(), "findings": rows, "violations": violations });
    Report { json, findings: violations }
}

pub fn count(root: &Path) -> usize {
    check(root).findings.len()
}
