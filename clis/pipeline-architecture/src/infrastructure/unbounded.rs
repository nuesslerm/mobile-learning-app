//! No unbounded calls (`wf check --unbounded`, issue 128): a network client, a `fetch`, a `curl` or a child process that can hang names its deadline.
//! A stalled provider once held a CI report job for eleven minutes because the child it waited on had none. Read from the tree, no toolchain; sites that
//! exist today are recorded in `data/unbounded-known.json`, keyed by file, kind and ordinal, so a file may only lose sites.
use crate::infrastructure::known::{self, find, Finding};
use crate::infrastructure::waits::{files, is_comment, is_test, lang_of, Lang, MINIFIED_LINE};
use regex::Regex;
use serde_json::{json, Value as Json};
use std::path::Path;

pub const KNOWN: &str = "clis/pipeline/data/unbounded-known.json";

/// The helpers wrap the deadline themselves, and this check names the patterns it looks for.
const HELPERS: [&str; 3] = ["libraries/waits/", "clis/pipeline-architecture/src/infrastructure/unbounded.rs", "clis/pipeline/tests/flow/unbounded.rs"];

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

/// Where a deadline counts: the lines around the call, or anywhere in the file (a client built once and shared).
enum Scope {
    Lines(usize),
    File,
}

struct Rule {
    kind: &'static str,
    lang: &'static [Lang],
    gate: Option<Regex>,
    pattern: Regex,
    bounded: Regex,
    scope: Scope,
    fix: &'static str,
}

fn rules() -> Vec<Rule> {
    let re = |p: &str| Regex::new(p).expect("unbounded rule");
    vec![
        Rule { kind: "http-client", lang: &[Lang::Rust], gate: None, pattern: re(r"\breqwest::(blocking::)?Client::(new|builder)\s*\(|\bblocking::Client::(new|builder)\s*\("), bounded: re(r"\.timeout\(|connect_timeout\(|read_timeout\("), scope: Scope::File, fix: "give the client `.timeout(..)`, and retry through `waits::retry`" },
        Rule { kind: "http-request", lang: &[Lang::Rust], gate: Some(re(r"\bcli_http\b")), pattern: re(r"\bRequest::new\s*\("), bounded: re(r"\.timeout\("), scope: Scope::Lines(6), fix: "chain `.timeout(..)` on the request" },
        Rule { kind: "child-wait", lang: &[Lang::Rust], gate: Some(re(r"\bCommand::new\s*\(")), pattern: re(r"\.(output|status)\(\)|\.wait(_with_output)?\(\)"), bounded: re(r"waits::|wait_until|try_wait|timeout|kill\("), scope: Scope::File, fix: "wait through `waits::wait_until` on `try_wait`, and kill the child at the deadline" },
        Rule { kind: "fetch", lang: &[Lang::Ts], gate: None, pattern: re(r"(^|[^.\w])fetch\s*\("), bounded: re(r"AbortSignal|signal\s*:|timeoutMs|withTimeout"), scope: Scope::File, fix: "pass `signal: AbortSignal.timeout(ms)`" },
        Rule { kind: "curl", lang: &[Lang::Shell], gate: None, pattern: re(r"(^|[\s;&|(`$])curl\s"), bounded: re(r"--max-time|--connect-timeout|\s-m\s*[0-9$]|waits_retry|wait_until"), scope: Scope::Lines(5), fix: "add `--max-time N` (and `--connect-timeout N`), retried through `waits_retry`" },
    ]
}

fn gather(root: &Path) -> (Vec<Finding>, usize) {
    let rules = rules();
    let mut found = Vec::new();
    let paths = files(root);
    for path in &paths {
        if is_test(path) || path.starts_with("docs/") || HELPERS.iter().any(|h| path.starts_with(h)) {
            continue;
        }
        let Some(lang) = lang_of(path) else { continue };
        let applicable: Vec<&Rule> = rules.iter().filter(|r| r.lang.contains(&lang)).collect();
        if applicable.is_empty() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(path)) else { continue };
        let lines: Vec<&str> = text.lines().collect();
        let mut ordinal: std::collections::BTreeMap<&str, usize> = Default::default();
        for (n, line) in lines.iter().enumerate() {
            if is_comment(line, lang) || line.len() > MINIFIED_LINE {
                continue;
            }
            for rule in &applicable {
                if !rule.pattern.is_match(line) || rule.gate.as_ref().is_some_and(|g| !g.is_match(&text)) {
                    continue;
                }
                let bounded = match rule.scope {
                    Scope::File => rule.bounded.is_match(&text),
                    Scope::Lines(k) => rule.bounded.is_match(&lines[n.saturating_sub(1)..(n + k).min(lines.len())].join("\n")),
                };
                if bounded {
                    continue;
                }
                let k = ordinal.entry(rule.kind).or_default();
                *k += 1;
                found.push(find(format!("{path}|{}#{k}", rule.kind), format!("{path}:{}: unbounded call ({}): {}; {}", n + 1, rule.kind, line.trim(), rule.fix)));
            }
        }
    }
    (found, paths.len())
}

/// Rewrites the known file from the current findings, keeping each reason it already has.
pub fn write_known(root: &Path) -> usize {
    let (found, _) = gather(root);
    let note = "Calls without a deadline that exist today (`wf check --unbounded`, issue 128). The file only shrinks: an entry that no longer occurs must be removed, and an entry added since HEAD fails the check. A key is file, kind and the ordinal of the site in the file.";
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
