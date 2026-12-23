//! The per-test rows (`CI_TEST`) of a weighted stage, read from what its Nx run already prints: a libtest `test <name> ... ok` line (stable libtest prints no time, so the
//! time is the one since the previous result of the same project, or since its binary started) or a vitest result line that ends in its own milliseconds. Nothing is run
//! twice and no runner flag changes, so no task hash moves. The rows go to the job-local database like `CI_UNIT`; the report job's merge sends them to the shared database.
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use wf_bucket::ci_db::{self, CiTestTotal, TestRow};
use wf_bucket::ci_metrics::Gauges;

/// The longest line kept whole: a line with no newline must not grow the buffer without limit.
const MAX_LINE: usize = 64 * 1024;

/// A test shorter than this (and passing) is not a row: a crate has thousands and the shared CI database would carry all of them for nothing.
const ROW_MIN_MS: i64 = 250;
/// A test of this many seconds or more is also a gauge.
const GAUGE_MIN_S: f64 = 10.0;

/// One test result seen in the stream, before the stage names its unit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seen {
    pub project: String,
    pub task: String,
    pub suite: String,
    pub test: String,
    pub ms: i64,
    pub passed: bool,
    pub reported: bool,
    pub failure: Option<Failure>,
}

/// What the runner printed of a failed test: the message, where it failed (`file:line`) and the first stack lines.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Failure {
    pub message: String,
    pub location: Option<String>,
    pub stack: Option<String>,
}

/// What one test binary (libtest's `test result:` line) or one vitest run (its `Tests` line) counted, fast tests included.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SeenTotal {
    pub project: String,
    pub task: String,
    pub suite: String,
    pub passed: i64,
    pub failed: i64,
    pub skipped: i64,
    pub ms: Option<i64>,
}

/// What a stage's stream yielded: its test results and the runners' counts.
#[derive(Debug, Clone, Default)]
pub(crate) struct Captured {
    pub seen: Vec<Seen>,
    pub totals: Vec<SeenTotal>,
}

/// The longest message and the stack lines kept of a failure.
const MESSAGE_LINES: usize = 8;
const MESSAGE_CHARS: usize = 600;
const STACK_LINES: usize = 5;

#[derive(Default)]
struct Lane {
    suite: String,
    /// When the previous result (or the binary's start) came; none when this lane has not seen one, so the first gap is unknown rather than since the epoch.
    last_ms: Option<i64>,
    /// Inside a failed test's captured output, whose `test x ... ok` lines are the test's own prints.
    in_failure: bool,
    /// The failed test whose output (libtest's `---- x stdout ----` block, vitest's `FAIL` block) is being read, and its lines so far.
    failing: Option<(String, Vec<String>)>,
}

/// The state of a stream: per project, the binary it is in and when its last result came (lines of parallel projects interleave).
#[derive(Default)]
pub(crate) struct Capture {
    lanes: BTreeMap<String, Lane>,
    tasks: BTreeMap<String, String>,
    pub seen: Vec<Seen>,
    pub totals: Vec<SeenTotal>,
}

fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// `crate-wf: rest` is project `crate-wf`; a line with no such prefix has an empty project.
fn split_prefix(line: &str) -> (&str, &str) {
    match line.split_once(": ") {
        Some((p, rest)) if !p.is_empty() && !p.contains(char::is_whitespace) && !p.contains("::") => (p, rest),
        _ => ("", line),
    }
}

/// `Running tests/flow.rs (target/debug/deps/flow-abc)` is suite `flow`; `Doc-tests x` is `doc`.
fn suite_of(rest: &str) -> String {
    if rest.starts_with("Doc-tests") {
        return "doc".to_string();
    }
    let file = rest.trim_start_matches("Running").trim().trim_start_matches("unittests").trim().split(" (").next().unwrap_or_default();
    std::path::Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or("tests").to_string()
}

/// The time libtest printed after the result (`<0.123s>` from `--report-time`, `(0.123s)`), when it did.
fn reported_ms(tail: &str) -> Option<i64> {
    let t = tail.trim().trim_start_matches(['<', '(']).trim_end_matches(['>', ')']).trim_end_matches('s');
    t.parse::<f64>().ok().map(|s| (s * 1000.0).round() as i64)
}

fn vitest_mark(rest: &str) -> Option<(bool, &str)> {
    let t = rest.trim_start();
    for (m, ok) in [("✓", true), ("✔", true), ("√", true), ("×", false), ("✗", false), ("✘", false)] {
        if let Some(r) = t.strip_prefix(m) {
            return Some((ok, r.trim()));
        }
    }
    None
}

/// `file:line` of `file:line:col` (a trailing `:` dropped).
fn file_line(at: &str) -> String {
    let at = at.trim().trim_end_matches(':');
    let mut parts: Vec<&str> = at.rsplitn(3, ':').collect();
    parts.reverse();
    match parts.as_slice() {
        [file, line, col] if line.parse::<u32>().is_ok() && col.parse::<u32>().is_ok() => format!("{file}:{line}"),
        _ => at.to_string(),
    }
}

fn clip(lines: &[&str]) -> String {
    let text = lines.iter().take(MESSAGE_LINES).copied().collect::<Vec<_>>().join("\n");
    text.chars().take(MESSAGE_CHARS).collect()
}

/// A libtest failure block: `thread 'x' panicked at file:line:col:`, then the message up to the backtrace note.
fn libtest_failure(lines: &[String]) -> Failure {
    let mut location = None;
    let mut message: Vec<&str> = Vec::new();
    let mut stack: Vec<&str> = Vec::new();
    for l in lines.iter().map(|l| l.trim_end()) {
        if let Some(at) = l.trim_start().strip_prefix("thread '").and_then(|r| r.split_once("' panicked at ")).map(|(_, at)| at) {
            location = Some(file_line(at));
        } else if l.trim_start().starts_with("note: run with `RUST_BACKTRACE") || l.trim_start().starts_with("stack backtrace:") {
            continue;
        } else if l.trim_start().starts_with("at ") || l.trim_start().split_once(": ").is_some_and(|(n, _)| n.trim().parse::<u32>().is_ok()) {
            stack.push(l.trim());
        } else if location.is_some() && !l.trim().is_empty() {
            message.push(l);
        }
    }
    Failure { message: clip(&message), location, stack: (!stack.is_empty()).then(|| stack.iter().take(STACK_LINES).copied().collect::<Vec<_>>().join("\n")) }
}

/// A vitest failure block: the error lines, then `❯ file:line:col` frames under a code excerpt (`12| ...`) that is not kept.
fn vitest_failure(lines: &[String]) -> Failure {
    let mut message: Vec<&str> = Vec::new();
    let mut frames: Vec<String> = Vec::new();
    for l in lines.iter().map(|l| l.trim()) {
        if let Some(frame) = l.strip_prefix("❯ ") {
            frames.push(frame.trim().to_string());
        } else if frames.is_empty() && !l.is_empty() && !l.contains('|') && !l.starts_with('^') {
            message.push(l);
        }
    }
    let location = frames.first().map(|f| file_line(f.rsplit(' ').next().unwrap_or(f)));
    Failure { message: clip(&message), location, stack: (!frames.is_empty()).then(|| frames.iter().take(STACK_LINES).cloned().collect::<Vec<_>>().join("\n")) }
}

/// `12 passed | 1 failed | 2 skipped (15)` as (passed, failed, skipped); todo counts as skipped.
fn vitest_counts(text: &str) -> Option<(i64, i64, i64)> {
    let mut counts = (0, 0, 0);
    let mut any = false;
    for part in text.split(" (").next().unwrap_or_default().split('|') {
        let mut words = part.split_whitespace();
        let (Some(n), Some(what)) = (words.next().and_then(|n| n.parse::<i64>().ok()), words.next()) else { continue };
        any = true;
        match what {
            "passed" => counts.0 += n,
            "failed" => counts.1 += n,
            "skipped" | "todo" => counts.2 += n,
            _ => {}
        }
    }
    any.then_some(counts)
}

/// `4.52s`, `450ms`, `1m 20s` as milliseconds.
fn duration_ms(text: &str) -> Option<i64> {
    let mut total = 0.0;
    let mut any = false;
    for w in text.split_whitespace() {
        let (n, scale) = if let Some(n) = w.strip_suffix("ms") { (n, 1.0) } else if let Some(n) = w.strip_suffix('s') { (n, 1000.0) } else if let Some(n) = w.strip_suffix('m') { (n, 60_000.0) } else { break };
        let Ok(v) = n.parse::<f64>() else { break };
        total += v * scale;
        any = true;
    }
    any.then_some(total.round() as i64)
}

/// libtest's `ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.52s`.
fn libtest_counts(text: &str) -> Option<(i64, i64, i64, Option<i64>)> {
    let body = text.split_once(". ")?.1;
    let mut counts = (0, 0, 0);
    let mut ms = None;
    for part in body.split(';') {
        let part = part.trim();
        if let Some(t) = part.strip_prefix("finished in ") {
            ms = duration_ms(t);
            continue;
        }
        let mut words = part.split_whitespace();
        let (Some(n), Some(what)) = (words.next().and_then(|n| n.parse::<i64>().ok()), words.next()) else { continue };
        match what {
            "passed" => counts.0 = n,
            "failed" => counts.1 = n,
            "ignored" => counts.2 = n,
            _ => {}
        }
    }
    Some((counts.0, counts.1, counts.2, ms))
}

impl Capture {
    /// Gives the failure read for `test` to its result, the newest failed one of the project.
    fn attach(&mut self, project: &str, name: &str, failure: Failure) {
        let matches = |s: &Seen| s.project == project && !s.passed && (s.test == name || format!("{} > {}", s.suite, s.test) == name || name.ends_with(&format!(" > {}", s.test)));
        if let Some(s) = self.seen.iter_mut().rev().find(|s| matches(s)) {
            s.failure = Some(failure);
        }
    }

    fn end_failure(&mut self, project: &str, vitest: bool) {
        let Some((name, lines)) = self.lanes.get_mut(project).and_then(|l| l.failing.take()) else { return };
        let failure = if vitest { vitest_failure(&lines) } else { libtest_failure(&lines) };
        self.attach(project, &name, failure);
    }

    /// Reads one complete output line that finished at `now_ms`.
    pub(crate) fn line(&mut self, now_ms: i64, raw: &str) {
        let clean = strip_ansi(raw);
        let trimmed = clean.trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end();
        if let Some(task) = trimmed.strip_prefix("nx run ") {
            let task = task.split_whitespace().next().unwrap_or_default();
            self.tasks.insert(task.split(':').next().unwrap_or_default().to_string(), task.to_string());
            return;
        }
        let (prefixed, rest) = split_prefix(clean.trim_end());
        // a single-task run prints no prefix: its lines belong to the one task seen
        let project = match (prefixed, self.tasks.len()) {
            ("", 1) => self.tasks.keys().next().cloned().unwrap_or_default(),
            _ => prefixed.to_string(),
        };
        let rest = rest.trim();
        let task = self.tasks.get(&project).cloned().unwrap_or_default();
        // vitest: ` FAIL  file > describe > test`, its error lines, then `⎯⎯⎯` closes the block
        let vitest_open = self.lanes.get(&project).is_some_and(|l| !l.in_failure && l.failing.is_some());
        if let Some(header) = rest.strip_prefix("FAIL ").filter(|h| h.contains(" > ")) {
            if vitest_open {
                self.end_failure(&project, true);
            }
            let header = header.trim().trim_start_matches('|').split_once("| ").map_or(header.trim(), |(_, h)| h);
            let mut parts: Vec<&str> = header.split(" > ").collect();
            if parts.len() > 1 && (parts[0].contains('/') || parts[0].contains(".test.") || parts[0].ends_with(".ts") || parts[0].ends_with(".tsx")) {
                parts.remove(0);
            }
            self.lanes.entry(project.clone()).or_default().failing = Some((parts.join(" > "), Vec::new()));
            return;
        }
        if vitest_open {
            if rest.starts_with('⎯') || rest.starts_with("Test Files ") || rest.starts_with("FAIL ") {
                self.end_failure(&project, true);
            } else {
                if let Some((_, lines)) = self.lanes.get_mut(&project).and_then(|l| l.failing.as_mut()) {
                    lines.push(rest.to_string());
                }
                return;
            }
        }
        if let Some(counts) = rest.strip_prefix("Tests ").and_then(vitest_counts) {
            self.totals.push(SeenTotal { project: project.clone(), task: task.clone(), suite: "vitest".into(), passed: counts.0, failed: counts.1, skipped: counts.2, ms: None });
            return;
        }
        if let Some(ms) = rest.strip_prefix("Duration ").and_then(|d| duration_ms(d.trim())) {
            if let Some(t) = self.totals.iter_mut().rev().find(|t| t.project == project && t.suite == "vitest" && t.ms.is_none()) {
                t.ms = Some(ms);
            }
            return;
        }
        if rest.starts_with("---- ") && rest.ends_with(" stdout ----") {
            self.end_failure(&project, false);
            let name = rest.trim_start_matches("---- ").trim_end_matches(" stdout ----").to_string();
            let lane = self.lanes.entry(project.clone()).or_default();
            lane.in_failure = true;
            lane.failing = Some((name, Vec::new()));
            return;
        }
        if rest == "failures:" || rest.starts_with("test result:") {
            self.end_failure(&project, false);
        }
        if let Some(counts) = rest.strip_prefix("test result:").and_then(|r| libtest_counts(r.trim())) {
            let suite = self.lanes.get(&project).map(|l| l.suite.clone()).unwrap_or_default();
            self.totals.push(SeenTotal { project: project.clone(), task: task.clone(), suite, passed: counts.0, failed: counts.1, skipped: counts.2, ms: counts.3 });
        }
        let lane = self.lanes.entry(project.clone()).or_default();
        if lane.in_failure && rest != "failures:" && !rest.starts_with("test result:") {
            if let Some((_, lines)) = lane.failing.as_mut() {
                lines.push(rest.to_string());
            }
        }
        if rest.starts_with("Running ") || rest.starts_with("Doc-tests ") {
            *lane = Lane { suite: suite_of(rest), last_ms: Some(now_ms), in_failure: false, failing: None };
            return;
        }
        if rest.starts_with("running ") && (rest.ends_with(" tests") || rest.ends_with(" test")) {
            lane.last_ms = Some(now_ms);
            return;
        }
        if rest == "failures:" || rest.starts_with("test result:") {
            lane.in_failure = false;
            return;
        }
        if let Some(body) = rest.strip_prefix("test ") {
            if lane.in_failure {
                return;
            }
            let Some((name, result)) = body.rsplit_once(" ... ") else { return };
            let (passed, tail) = match (result.strip_prefix("ok"), result.strip_prefix("FAILED")) {
                (Some(t), _) => (true, t),
                (_, Some(t)) => (false, t),
                _ => {
                    lane.last_ms = Some(now_ms);
                    return;
                }
            };
            let exact = reported_ms(tail);
            let ms = exact.unwrap_or_else(|| lane.last_ms.map_or(0, |last| (now_ms - last).max(0)));
            lane.last_ms = Some(now_ms);
            self.seen.push(Seen { project, task, suite: lane.suite.clone(), test: name.trim().to_string(), ms, passed, reported: exact.is_some(), failure: None });
            return;
        }
        if let Some((passed, body)) = vitest_mark(rest) {
            let Some((name, tail)) = body.rsplit_once(' ') else { return };
            let Some(ms) = tail.strip_suffix("ms").and_then(|n| n.parse::<f64>().ok()) else { return };
            let (suite, test) = match name.split_once(" > ") {
                Some((file, test)) => (file.trim().to_string(), test.trim().to_string()),
                None => (name.split(" (").next().unwrap_or(name).trim().to_string(), "(file)".to_string()),
            };
            self.seen.push(Seen { project, task, suite, test, ms: ms.round() as i64, passed, reported: true, failure: None });
        }
    }
}

/// Copies what `out` carries to `sink` as it arrives and feeds every complete line, with the time it ended, to the capture.
pub(crate) fn tee<R: Read, W: Write>(mut out: R, mut sink: W, capture: &Mutex<Capture>) {
    let (mut buf, mut line) = ([0u8; 8192], Vec::new());
    loop {
        let n = match out.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        let _ = sink.write_all(&buf[..n]);
        for &b in &buf[..n] {
            if b == b'\n' {
                let now = wf_kit::time::now_ms() as i64;
                capture.lock().unwrap_or_else(std::sync::PoisonError::into_inner).line(now, &String::from_utf8_lossy(&line));
                line.clear();
            } else if line.len() < MAX_LINE {
                line.push(b);
            }
        }
    }
}

/// A test runs alone when its target is one of the `--test-threads=1` suites (`tooling/nx/rust.ts`): then the time since the previous result is its own.
fn serial(task: &str) -> bool {
    let target = crate::infrastructure::nx_ledger::target_of(task);
    ["integration", "e2e", "verify", "replay-"].iter().any(|k| target.contains(k))
}

/// The rows of a stage's stream: the slow tests and every failed one (and a passing one that replaces a failed row of an earlier call), each in the unit its Nx task
/// belongs to. A task Nx replayed from its cache printed old results: it has none. The same test twice keeps the failed one, else the longer.
/// The outcome of a test that failed earlier in the same job and passed on a later call: a bug in the test or the product (owner rule: no flaky tests), never a green row.
pub(crate) const FLAKY: &str = "flaky";
const FLAKY_NOTE: &str = "passed after failing earlier in this job: root-cause it, never rerun it";

pub(crate) fn rows(run: &str, scope: super::ci_units::RunScope<'_>, target: &str, seen: &[Seen], replayed: &[&str], failed_before: &[(String, String, String)]) -> Vec<TestRow> {
    let stage = scope.label();
    let job = crate::infrastructure::ci_units::row_job_of(stage);
    let first = target.split(',').next().unwrap_or_default();
    let mut out: Vec<TestRow> = Vec::new();
    let mut at: std::collections::HashMap<(String, String, String), usize> = std::collections::HashMap::new();
    for s in seen {
        let task = if s.task.is_empty() { format!("{}:{first}", s.project) } else { s.task.clone() };
        if replayed.contains(&task.as_str()) {
            continue;
        }
        let unit = scope.unit_of(&task).unwrap_or_else(|| s.project.clone());
        let key = (unit.clone(), s.suite.clone(), s.test.clone());
        if s.ms < ROW_MIN_MS && s.passed && !failed_before.contains(&key) {
            continue;
        }
        let basis = if s.reported { "reported" } else if serial(&task) { "serial" } else { "gap" };
        let f = s.failure.clone().filter(|_| !s.passed).unwrap_or_default();
        let flaky = s.passed && failed_before.contains(&key);
        let outcome = if flaky { FLAKY } else if s.passed { "ok" } else { "failed" };
        let row = TestRow {
            run: run.to_string(), job: job.clone(), stage: stage.to_string(), unit, suite: s.suite.clone(), test: s.test.clone(), ms: s.ms, outcome: outcome.to_string(),
            basis: basis.to_string(), failure: if flaky { Some(FLAKY_NOTE.to_string()) } else { (!f.message.is_empty()).then_some(f.message) }, location: f.location, stack: f.stack,
        };
        match at.get(&key) {
            Some(&i) if out[i].outcome == "failed" && row.outcome != "failed" => {}
            Some(&i) if out[i].outcome != "failed" && row.outcome == "failed" || row.ms > out[i].ms => out[i] = row,
            Some(_) => {}
            None => {
                at.insert(key, out.len());
                out.push(row);
            }
        }
    }
    out
}

/// The counts of the binaries that ran (a replayed task printed old ones), each in the unit its task belongs to.
pub(crate) fn totals(run: &str, scope: super::ci_units::RunScope<'_>, target: &str, seen: &[SeenTotal], replayed: &[&str]) -> Vec<CiTestTotal> {
    let stage = scope.label();
    let job = crate::infrastructure::ci_units::row_job_of(stage);
    let first = target.split(',').next().unwrap_or_default();
    let mut out: BTreeMap<(String, String), CiTestTotal> = BTreeMap::new();
    for t in seen {
        let task = if t.task.is_empty() { format!("{}:{first}", t.project) } else { t.task.clone() };
        if replayed.contains(&task.as_str()) {
            continue;
        }
        let unit = scope.unit_of(&task).unwrap_or_else(|| t.project.clone());
        let row = out.entry((unit.clone(), t.suite.clone())).or_insert(CiTestTotal { run_id: run.into(), job: job.clone(), stage: stage.into(), unit, suite: t.suite.clone(), passed: 0, failed: 0, skipped: 0, ms: None });
        row.passed += t.passed;
        row.failed += t.failed;
        row.skipped += t.skipped;
        row.ms = match (row.ms, t.ms) {
            (Some(a), Some(b)) => Some(a + b),
            (a, b) => a.or(b),
        };
    }
    out.into_values().collect()
}

/// What the Nx run printed, as rows in the job-local database; `replayed` are the tasks Nx took from its cache.
pub(crate) fn persist(scope: super::ci_units::RunScope<'_>, target: &str, captured: &Captured, replayed: &[&str]) -> Vec<TestRow> {
    let Some(run) = std::env::var("GITHUB_RUN_ID").ok().filter(|v| !v.is_empty()).filter(|_| scope.weighted()) else { return Vec::new() };
    let stage = scope.label();
    let counted = totals(&run, scope, target, &captured.totals, replayed);
    if !counted.is_empty() {
        if let Err(why) = ci_db::record_test_totals_local(&counted) {
            wf_kit::wf_err!("wf: ci test counts not recorded: {why}");
        }
    }
    let failed_before = ci_db::failed_tests_local(&run, &crate::infrastructure::ci_units::row_job_of(stage), stage);
    let rows = rows(&run, scope, target, &captured.seen, replayed, &failed_before);
    if rows.is_empty() {
        return rows;
    }
    if let Err(why) = ci_db::record_tests_local(&rows) {
        wf_kit::wf_err!("wf: ci tests not recorded: {why}");
    }
    rows
}

/// What the capture has seen so far; a failure block the stream ended inside is closed.
pub(crate) fn snapshot(capture: &Mutex<Capture>) -> Captured {
    let mut c = capture.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let open: Vec<(String, bool)> = c.lanes.iter().filter(|(_, l)| l.failing.is_some()).map(|(p, l)| (p.clone(), !l.in_failure)).collect();
    for (project, vitest) in open {
        c.end_failure(&project, vitest);
    }
    Captured { seen: c.seen.clone(), totals: c.totals.clone() }
}

/// One e2e unit's run (`wf test run`) as a test row of its stage with the script's `run_flow` steps, so the Tests tab shows its steps and failure; nothing off CI.
pub(crate) fn record_e2e(platform: &str, test: &str, slug: &str, script: &str, result: &serde_json::Value) {
    let Some(run) = std::env::var("GITHUB_RUN_ID").ok().filter(|v| !v.is_empty()) else { return };
    let lane = std::env::var("WF_CI_LANE").ok().filter(|v| !v.is_empty());
    let (row, steps) = e2e_rows(&run, platform, lane.as_deref(), test, slug, script, result);
    if let Err(why) = ci_db::record_tests_local(&[row]).and_then(|_| ci_db::record_test_steps_local(&steps)) {
        wf_kit::wf_err!("wf: e2e test not recorded: {why}");
    }
}

pub(crate) fn e2e_rows(run: &str, platform: &str, lane: Option<&str>, test: &str, slug: &str, script: &str, result: &serde_json::Value) -> (TestRow, Vec<ci_db::CiTestStep>) {
    let stage = lane.map_or_else(|| format!("{platform}-e2e-tests"), str::to_string);
    let job = crate::infrastructure::ci_units::row_job_of(&stage);
    // an iOS case is its own unit (`ci_units::ios_case`); a browser or Android test is the unit the plan names
    let unit = if platform == "ios" { slug.to_string() } else { test.to_string() };
    let passed = result["verdict"] == "pass";
    let timeline: Vec<&serde_json::Value> = result["timing"]["timeline"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let base = timeline.iter().filter_map(|v| v["t0"].as_i64()).min().unwrap_or(0);
    let steps: Vec<ci_db::CiTestStep> = timeline
        .iter()
        .filter(|v| v["kind"] == "step")
        .enumerate()
        .map(|(i, v)| ci_db::CiTestStep {
            run_id: run.into(), job: job.clone(), stage: stage.clone(), unit: unit.clone(), suite: script.into(), test: slug.into(), idx: i as i64,
            name: v["name"].as_str().unwrap_or_default().into(), t0_ms: v["t0"].as_i64().unwrap_or(base) - base, ms: v["ms"].as_i64().unwrap_or(0), outcome: v["outcome"].as_str().unwrap_or("ok").into(),
        })
        .collect();
    let failed_step = timeline.iter().filter(|v| v["outcome"].as_str().is_some_and(|o| o != "ok")).find_map(|v| v["line"].as_str().map(str::to_string));
    let tail: Vec<&str> = result["logTail"].as_array().map(|a| a.iter().filter_map(|l| l.as_str()).filter(|l| !l.trim().is_empty()).collect()).unwrap_or_default();
    let stack = (!passed && !tail.is_empty()).then(|| tail[tail.len().saturating_sub(STACK_LINES)..].join("\n"));
    let note = result["note"].as_str().filter(|n| !n.is_empty()).map(|n| n.chars().take(MESSAGE_CHARS).collect::<String>());
    let row = TestRow {
        run: run.into(), job, stage, unit, suite: script.into(), test: slug.into(), ms: (result["durationS"].as_f64().unwrap_or(0.0) * 1000.0).round() as i64,
        outcome: if passed { "ok" } else { "failed" }.into(), basis: "reported".into(),
        failure: if passed { None } else { note.or_else(|| Some(format!("verdict {}", result["verdict"].as_str().unwrap_or("unknown")))) }, location: failed_step.filter(|_| !passed), stack,
    };
    (row, steps)
}

/// `ci.test.duration_s{stage,unit::test}` of each test of 10 s or more whose time is its own: a `gap` row of a parallel binary may name a test that only finished late.
pub(crate) fn gauges(into: &mut Gauges, rows: &[TestRow]) {
    for t in rows.iter().filter(|t| t.basis != "gap") {
        let seconds = t.ms as f64 / 1000.0;
        if seconds >= GAUGE_MIN_S {
            into.set("ci.test.duration_s", &t.stage, &format!("{}::{}", t.unit, t.test), seconds);
        }
    }
}

/// Whether a stage's Nx output is read at all: a CI job of a weighted stage.
pub(crate) fn capturing(scope: super::ci_units::RunScope<'_>) -> bool {
    std::env::var("GITHUB_RUN_ID").is_ok_and(|v| !v.is_empty()) && scope.weighted()
}

pub(crate) fn shared() -> Arc<Mutex<Capture>> {
    Arc::new(Mutex::new(Capture::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(lines: &[(i64, &str)]) -> Vec<Seen> {
        let mut c = Capture::default();
        for (t, l) in lines {
            c.line(*t, l);
        }
        c.seen
    }

    #[test]
    fn given_libtest_lines_when_read_then_each_result_is_the_time_since_the_one_before_it() {
        let seen = feed(&[
            (1000, "crate-wf:      Running tests/flow.rs (clis/target/debug/deps/flow-8cb0)"),
            (1100, "crate-wf: running 3 tests"),
            (1600, "crate-wf: test a::fast ... ok"),
            (9600, "crate-wf: test a::slow ... ok"),
            (9700, "crate-wf: test a::bad ... FAILED"),
            (9800, "crate-wf: test a::skipped ... ignored"),
        ]);
        assert_eq!(seen.iter().map(|s| (s.suite.as_str(), s.test.as_str(), s.ms, s.passed)).collect::<Vec<_>>(), [("flow", "a::fast", 500, true), ("flow", "a::slow", 8000, true), ("flow", "a::bad", 100, false)]);
    }

    #[test]
    fn given_two_projects_interleaved_when_read_then_each_keeps_its_own_clock() {
        let seen = feed(&[(0, "p1: running 1 test"), (0, "p2: running 1 test"), (5000, "p2: test b ... ok"), (9000, "p1: test a ... ok")]);
        assert_eq!(seen.iter().map(|s| (s.project.as_str(), s.ms)).collect::<Vec<_>>(), [("p2", 5000), ("p1", 9000)]);
    }

    #[test]
    fn given_a_time_libtest_printed_when_read_then_it_wins_over_the_gap() {
        let seen = feed(&[(0, "running 1 test"), (9000, "test a ... ok <1.250s>")]);
        assert_eq!((seen[0].ms, seen[0].reported), (1250, true));
    }

    #[test]
    fn given_an_nx_header_when_a_test_follows_then_the_row_names_that_task_and_the_serial_targets_are_exact() {
        let seen = feed(&[(0, "> nx run crate-x:cargo-integration"), (0, "crate-x: running 1 test"), (3000, "crate-x: test t ... ok")]);
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("integration", &["run:integration"]), "cargo-integration", &seen, &[], &[]);
        assert_eq!((rows[0].unit.as_str(), rows[0].basis.as_str(), rows[0].ms), ("crate-x", "serial", 3000));
    }

    #[test]
    fn given_vitest_lines_when_read_then_the_printed_milliseconds_are_the_time() {
        let seen = feed(&[(0, "app:  ✓ src/a.test.ts > suite > does it 12ms"), (0, "app:  ✓ src/b.test.ts (4 tests) 845ms"), (0, "app:  Duration  4.5s")]);
        assert_eq!(seen.iter().map(|s| (s.suite.as_str(), s.test.as_str(), s.ms)).collect::<Vec<_>>(), [("src/a.test.ts", "suite > does it", 12), ("src/b.test.ts", "(file)", 845)]);
    }

    #[test]
    fn given_fast_passing_tests_when_rows_are_made_then_only_slow_and_failed_ones_are_kept() {
        let s = |test: &str, ms, passed| Seen { project: "p".into(), task: String::new(), suite: "flow".into(), test: test.into(), ms, passed, reported: false, failure: None };
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "cargo-flow", &[s("quick", 10, true), s("slow", 400, true), s("bad", 5, false)], &[], &[]);
        assert_eq!(rows.iter().map(|r| r.test.as_str()).collect::<Vec<_>>(), ["slow", "bad"]);
    }

    #[test]
    fn given_a_test_line_before_any_start_line_when_read_then_its_time_is_unknown_not_since_the_epoch() {
        let seen = feed(&[(1_700_000_000_000, "p: test a ... ok"), (1_700_000_002_000, "p: test b ... ok")]);
        assert_eq!(seen.iter().map(|s| s.ms).collect::<Vec<_>>(), [0, 2000]);
    }

    #[test]
    fn given_a_run_with_no_prefix_when_one_task_header_was_seen_then_its_lines_belong_to_that_task() {
        let seen = feed(&[(0, "> nx run app:cargo-integration  [local cache]"), (0, "running 1 test"), (3000, "test t ... ok")]);
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("integration", &["run:integration"]), "cargo-integration", &seen, &[], &[]);
        assert_eq!((seen[0].project.as_str(), seen[0].task.as_str(), rows[0].unit.as_str(), rows[0].basis.as_str()), ("app", "app:cargo-integration", "app", "serial"));
    }

    #[test]
    fn given_a_failed_tests_captured_output_when_it_prints_result_lines_then_they_are_not_results() {
        let seen = feed(&[
            (0, "p: running 2 tests"),
            (1000, "p: test a ... FAILED"),
            (1000, "p: ---- a stdout ----"),
            (1100, "p: test echoed ... ok"),
            (1100, "p: failures:"),
            (1100, "p: test result: FAILED. 0 passed; 1 failed"),
        ]);
        assert_eq!(seen.iter().map(|s| s.test.as_str()).collect::<Vec<_>>(), ["a"]);
    }

    #[test]
    fn given_a_task_nx_replayed_when_rows_are_made_then_its_old_output_is_not_a_row() {
        let seen = feed(&[(0, "> nx run app:test"), (0, "app:  ✓ src/b.test.ts (4 tests) 845ms")]);
        assert!(rows("1", crate::infrastructure::ci_units::RunScope::named("rust-checks", &["on:rust", "run:checks"]), "test", &seen, &["app:test"], &[]).is_empty());
        assert_eq!(rows("1", crate::infrastructure::ci_units::RunScope::named("rust-checks", &["on:rust", "run:checks"]), "test", &seen, &[], &[]).len(), 1);
    }

    #[test]
    fn given_the_same_vitest_title_twice_when_rows_are_made_then_the_longer_one_is_kept() {
        let seen = feed(&[(0, "app:  ✓ a.test.ts > same 300ms"), (0, "app:  ✓ a.test.ts > same 900ms"), (0, "app:  ✓ a.test.ts > same 400ms")]);
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "test", &seen, &[], &[]);
        assert_eq!(rows.iter().map(|r| r.ms).collect::<Vec<_>>(), [900]);
    }

    #[test]
    fn given_a_failed_row_of_an_earlier_call_when_the_retry_passes_fast_then_it_is_recorded_as_flaky_not_ok() {
        let seen = feed(&[(0, "p:   Running tests/flow.rs (x/flow-1)"), (50, "p: test a ... ok")]);
        let failed = [("p".to_string(), "flow".to_string(), "a".to_string())];
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "cargo-flow", &seen, &[], &failed);
        assert_eq!(rows.iter().map(|r| r.outcome.as_str()).collect::<Vec<_>>(), [FLAKY]);
    }

    #[test]
    fn given_a_failed_row_of_an_earlier_call_when_the_retry_fails_again_then_it_stays_failed_not_flaky() {
        let seen = feed(&[(0, "p:   Running tests/flow.rs (x/flow-1)"), (50, "p: test a ... FAILED")]);
        let failed = [("p".to_string(), "flow".to_string(), "a".to_string())];
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "cargo-flow", &seen, &[], &failed);
        assert_eq!(rows.iter().map(|r| r.outcome.as_str()).collect::<Vec<_>>(), ["failed"]);
    }

    #[test]
    fn given_a_retry_that_passes_after_a_failure_when_the_row_is_made_then_it_says_to_root_cause_it() {
        let seen = feed(&[(0, "p:   Running tests/flow.rs (x/flow-1)"), (50, "p: test a ... ok")]);
        let failed = [("p".to_string(), "flow".to_string(), "a".to_string())];
        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "cargo-flow", &seen, &[], &failed);
        assert_eq!(rows[0].failure.as_deref(), Some(FLAKY_NOTE));
    }

    #[test]
    fn given_a_gap_row_over_ten_seconds_when_gauges_are_set_then_only_a_trusted_time_is_a_gauge() {
        let row = |basis: &str| TestRow { run: "1".into(), job: "j".into(), stage: "s".into(), unit: "u".into(), suite: "flow".into(), test: basis.into(), ms: 20_000, outcome: "ok".into(), basis: basis.into(), failure: None, location: None, stack: None };
        let mut g = Gauges::default();
        gauges(&mut g, &[row("gap"), row("serial")]);
        assert_eq!(g.readings().len(), 1);
    }

    fn captured(lines: &[&str]) -> Captured {
        let capture = Mutex::new(Capture::default());
        for l in lines {
            capture.lock().unwrap().line(0, l);
        }
        snapshot(&capture)
    }

    #[test]
    fn given_a_failed_libtest_test_when_its_stdout_block_is_read_then_the_row_carries_the_panic_message_and_its_file_and_line() {
        let c = captured(&[
            "p:      Running tests/flow.rs (x/flow-1)",
            "p: test a::bad ... FAILED",
            "p: failures:",
            "p: ---- a::bad stdout ----",
            "p: thread 'a::bad' panicked at clis/p/tests/flow.rs:42:9:",
            "p: assertion `left == right` failed",
            "p:   left: 1",
            "p:  right: 2",
            "p: note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
            "p: failures:",
            "p:     a::bad",
            "p: test result: FAILED. 3 passed; 1 failed; 2 ignored; 0 measured; 0 filtered out; finished in 1.50s",
        ]);

        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "cargo-flow", &c.seen, &[], &[]);

        assert_eq!(rows[0].failure.as_deref(), Some("assertion `left == right` failed\nleft: 1\nright: 2"));
        assert_eq!(rows[0].location.as_deref(), Some("clis/p/tests/flow.rs:42"));
        let t = &c.totals[0];
        assert_eq!((t.suite.as_str(), t.passed, t.failed, t.skipped, t.ms), ("flow", 3, 1, 2, Some(1500)));
    }

    #[test]
    fn given_a_failed_vitest_test_when_its_fail_block_is_read_then_the_row_carries_the_error_the_first_frame_and_the_counts() {
        let c = captured(&[
            "app:  × CI home > given a run, then a chip 812ms",
            "app: ⎯⎯⎯⎯⎯⎯⎯ Failed Tests 1 ⎯⎯⎯⎯⎯⎯⎯",
            "app:  FAIL  features/dashboards/ui/a.flow.test.tsx > CI home > given a run, then a chip",
            "app: AssertionError: expected '1 failed' to be '2 failed'",
            "app: Expected: \"2 failed\"",
            "app:  ❯ features/dashboards/ui/a.flow.test.tsx:42:7",
            "app:      40|   await open();",
            "app:  ❯ features/dashboards/ui/helpers.ts:9:3",
            "app: ⎯⎯⎯⎯⎯⎯⎯[1/1]⎯",
            "app:       Tests  412 passed | 1 failed | 3 skipped (416)",
            "app:    Duration  1m 20s (transform 2s)",
        ]);

        let rows = rows("1", crate::infrastructure::ci_units::RunScope::named("rust-flow", &["on:rust", "run:flow"]), "test:flow", &c.seen, &[], &[]);

        assert_eq!((rows[0].suite.as_str(), rows[0].test.as_str()), ("CI home", "given a run, then a chip"));
        assert_eq!(rows[0].failure.as_deref(), Some("AssertionError: expected '1 failed' to be '2 failed'\nExpected: \"2 failed\""));
        assert_eq!(rows[0].location.as_deref(), Some("features/dashboards/ui/a.flow.test.tsx:42"));
        assert_eq!(rows[0].stack.as_deref().map(|s| s.lines().count()), Some(2));
        let t = &c.totals[0];
        assert_eq!((t.suite.as_str(), t.passed, t.failed, t.skipped, t.ms), ("vitest", 412, 1, 3, Some(80_000)));
    }

    #[test]
    fn given_counts_of_a_replayed_task_and_of_one_that_ran_when_totals_are_made_then_only_the_one_that_ran_counts() {
        let c = captured(&["> nx run a:test", "a:       Tests  5 passed (5)", "> nx run b:test", "b:       Tests  7 passed (7)"]);

        let totals = totals("1", crate::infrastructure::ci_units::RunScope::named("rust-checks", &["on:rust", "run:checks"]), "test", &c.totals, &["a:test"]);

        assert_eq!(totals.iter().map(|t| (t.unit.as_str(), t.passed)).collect::<Vec<_>>(), [("b", 7)]);
    }

    #[test]
    fn given_a_failed_e2e_unit_when_it_is_made_a_row_then_its_steps_start_from_the_script_and_the_failing_steps_line_is_the_location() {
        let result = serde_json::json!({
            "verdict": "fail", "note": "the editor never showed the method body", "durationS": 61.5,
            "logTail": ["open", "", "type", "error: timeout waiting for Body"],
            "timing": { "timeline": [
                { "kind": "phase", "name": "script", "t0": 1000, "ms": 60000, "outcome": "ok" },
                { "kind": "step", "name": "open the editor", "t0": 1200, "ms": 4000, "outcome": "ok", "line": "e2e/editor-typing.lua:18" },
                { "kind": "step", "name": "type three lines", "t0": 5200, "ms": 50000, "outcome": "error", "line": "e2e/editor-typing.lua:58" }
            ] }
        });

        let (row, steps) = e2e_rows("9", "browser", None, "editor-typing", "editor-typing", "e2e/editor-typing.lua", &result);

        assert_eq!((row.stage.as_str(), row.unit.as_str(), row.ms, row.outcome.as_str()), ("browser-e2e-tests", "editor-typing", 61_500, "failed"));
        assert_eq!((row.failure.as_deref(), row.location.as_deref()), (Some("the editor never showed the method body"), Some("e2e/editor-typing.lua:58")));
        assert_eq!(steps.iter().map(|s| (s.name.as_str(), s.t0_ms, s.ms, s.outcome.as_str())).collect::<Vec<_>>(), [("open the editor", 200, 4000, "ok"), ("type three lines", 4200, 50_000, "error")]);
        let (row, steps) = e2e_rows("9", "browser", Some("browser-priority"), "editor-typing", "editor-typing", "e2e/editor-typing.lua", &result);
        assert_eq!((row.stage.as_str(), row.unit.as_str()), ("browser-priority", "editor-typing"));
        assert!(steps.iter().all(|step| step.stage == "browser-priority"));
    }

    struct Interrupting(u8);
    impl Read for Interrupting {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.0 += 1;
            match self.0 {
                1 => Err(std::io::ErrorKind::Interrupted.into()),
                2 => {
                    buf[..18].copy_from_slice(b"p: test a ... ok\n\n");
                    Ok(18)
                }
                _ => Ok(0),
            }
        }
    }

    #[test]
    fn given_an_interrupted_read_when_teeing_then_the_rest_is_still_copied_and_read() {
        let capture = Mutex::new(Capture::default());
        let mut sink = Vec::new();
        tee(Interrupting(0), &mut sink, &capture);
        assert_eq!((sink.len(), snapshot(&capture).seen.len()), (18, 1));
    }
}
