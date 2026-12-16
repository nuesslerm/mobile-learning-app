use serde_json::{json, Value};
use std::process::Command;
use wf_kit::args::{parse_spec, Positional, Spec};

const RENDER_PACKAGES: &[&str] = &["mla-tamagui", "@feature/coding-agent"];
const RENDER_OPTIONS: Spec = Spec {
    values: &["skin", "journey", "out", "report"],
    positional: Positional::None,
    ..Spec::NONE
};

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, options) = args.split_first()?;
    match verb.as_str() {
        "frames" => wf_kit::json_mode::run(options, wf_bench::run_perf_frames),
        "history" => history(options),
        "report" => wf_kit::json_mode::run(options, report),
        "seal" => seal(options),
        "stream" => stream(options),
        "renders" => wf_kit::json_mode::run(options, renders),
        _ => None,
    }
}

fn stream(args: &[String]) -> Option<i32> {
    let parsed = parse_spec(args, &Spec { values: &["port", "log", "site", "host-process", "functions-from"], positional: Positional::None, ..Spec::NONE })?;
    let addr = format!("127.0.0.1:{}", parsed.val("port").unwrap_or("8099"));
    let (log, site) = (parsed.val("log").map(Into::into), parsed.val("site").map(Into::into));
    println!("{}", json!({ "ok": true, "listening": format!("http://{addr}"), "feed": ["POST /samples", "GET /poll?from=N", "GET /summary.json", "GET /export.json"], "log": parsed.val("log"), "site": parsed.val("site") }));
    match perf_stream::run(&addr, perf_stream::Options { log, site, host_process: parsed.val("host-process").map(Into::into), functions_from: parsed.val("functions-from").map(Into::into) }) {
        Ok(()) => Some(0),
        Err(error) => { println!("{}", json!({ "ok": false, "error": error })); Some(1) }
    }
}

fn history(args: &[String]) -> Option<i32> {
    use wf_bucket::frame_history;
    let parsed = parse_spec(args, &Spec {
        values: &["import", "ci-run", "profile"],
        flags: &["sync", "share"],
        positional: Positional::None,
        ..Spec::NONE
    })?;
    let operation = || -> Result<Value, String> {
        let path = frame_history::database_path().ok_or("frame history is disabled")?;
        let imported = match parsed.val("import") {
            Some(file) => {
                let report = serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                frame_history::import(&path, &report, parsed.val("ci-run"), parsed.val("profile"))?
            }
            None if parsed.val("ci-run").is_some() || parsed.val("profile").is_some() => return Err("--ci-run and --profile require --import".into()),
            None => 0,
        };
        let shared = if parsed.flag("share") { share_history(&path)? } else { 0 };
        let sync = if parsed.flag("sync") { sync_history(&path)? } else { Value::Null };
        let rows: Vec<Value> = frame_history::series_counts(&path)?.into_iter()
            .map(|s| json!({ "SOURCE": s.source, "PLATFORM": s.platform, "PROFILE": s.profile, "METRICS": s.metrics, "RUNS": s.runs })).collect();
        Ok(json!({ "ok": true, "database": path, "imported": imported, "sync": sync, "shared": shared, "series": rows }))
    };
    match operation() {
        Ok(result) => { println!("{result}"); Some(0) }
        Err(error) => { println!("{}", json!({ "ok": false, "error": error })); Some(1) }
    }
}

const REPORT_OPTIONS: Spec = Spec {
    values: &["run", "journey", "platform", "baseline", "threshold", "trend", "out"],
    positional: Positional::None,
    ..Spec::NONE
};

fn report(args: &[String]) -> Option<i32> {
    use wf_bucket::frame_history::{self, BaselineChoice, ReportRequest};
    let parsed = parse_spec(args, &REPORT_OPTIONS)?;
    let number = |name: &str, default: f64| -> Result<f64, String> {
        match parsed.val(name) {
            None => Ok(default),
            Some(text) => text.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).ok_or(format!("--{name} must be a number of at least 0, got {text}")),
        }
    };
    let outcome = || -> Result<(Value, String), String> {
        let baseline = match parsed.val("baseline") {
            None | Some("previous") => BaselineChoice::Previous,
            Some("main") => BaselineChoice::Main,
            Some(id) => BaselineChoice::Run(id.to_string()),
        };
        let request = ReportRequest {
            ci_run: parsed.val("run").map(String::from),
            journey: parsed.val("journey").map(String::from),
            platform: parsed.val("platform").map(String::from),
            baseline,
            threshold_pct: number("threshold", 10.0)?,
            trend: number("trend", 10.0)? as usize,
        };
        let path = frame_history::database_path().ok_or("frame history is disabled; unset WF_PERFORMANCE_DB=off or point it at a database")?;
        if !path.exists() {
            return Err(format!("no performance database at {}; record a run with `wf perf frames --journey tamil-review` or import one with `wf perf history --import <frames.json>`", path.display()));
        }
        let reports = frame_history::build_reports(&path, &request)?;
        if reports.is_empty() {
            let filters = [("run", &request.ci_run), ("journey", &request.journey), ("platform", &request.platform)].iter()
                .filter_map(|(name, value)| value.as_ref().map(|v| format!(" --{name} {v}"))).collect::<String>();
            return Err(format!("no performance runs{} in {}; list what it holds with `wf perf history`, then record a run with `wf perf frames --journey tamil-review`", if filters.is_empty() { String::new() } else { format!(" for{filters}") }, path.display()));
        }
        let generated_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let document = frame_history::report_model::document(&path.display().to_string(), generated_at, reports);
        let text = report_text(&document);
        let value = serde_json::to_value(&document).map_err(|e| e.to_string())?;
        if let Some(out) = parsed.val("out") {
            let mut file = json!({ "ok": true });
            file.as_object_mut().into_iter().for_each(|o| o.extend(value.as_object().cloned().unwrap_or_default()));
            write_atomically(std::path::Path::new(out), &file.to_string())?;
        }
        Ok((value, text))
    };
    Some(match outcome() {
        Ok((document, text)) => {
            if !args.iter().any(|arg| arg == "--json") {
                print!("{text}");
            }
            wf_kit::json_mode::set_result(document);
            0
        }
        Err(error) => {
            eprintln!("wf perf report: {error}");
            2
        }
    })
}

fn write_atomically(path: &std::path::Path, text: &str) -> Result<(), String> {
    let io = |p: &std::path::Path, e: std::io::Error| format!("cannot write {}: {e}", p.display());
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| io(path, e))
}

fn report_text(document: &wf_bucket::frame_history::report_model::PerfReportDocument) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for report in &document.reports {
        let run = &report.run;
        let _ = writeln!(out, "{} {} run {} (sha {}, {}, ci run {})", report.platform, report.journey, run.id, run.app_sha, wf_bucket::frame_history::iso(run.recorded_at), run.ci_run_id);
        match &report.baseline {
            Some(base) => { let _ = writeln!(out, "  baseline {} (sha {}, {})", base.id, base.app_sha, wf_bucket::frame_history::iso(base.recorded_at)); }
            None => { let _ = writeln!(out, "  baseline none: no earlier run measured the same way"); }
        }
        for r in &report.regressions {
            let _ = writeln!(out, "  {:<18} {:>12.2} -> {:>12.2} {:>+8.1}%  {}", r.metric, r.baseline, r.value, r.delta_pct, r.verdict);
        }
        let _ = writeln!(out, "  frames {}, profile rows {}, spans {}, metrics trended {}", report.frames.as_ref().map_or(0, |f| f.frames), report.profile.len(), report.spans.len(), report.trend.len());
    }
    let s = &document.summary;
    let _ = writeln!(out, "{} regressed, {} improved, {} same", s.regressed, s.improved, s.same);
    out
}

fn seal(args: &[String]) -> Option<i32> {
    use std::io::{Read, Write};
    use wf_bucket::{ci_db, frame_history, seal_filter};
    let (step, options) = args.split_first()?;
    let spec = Spec { values: &["wf", "path"], positional: Positional::None, ..Spec::NONE };
    let filter = |smudge: bool| -> Result<(), String> {
        let mut input = Vec::new();
        std::io::stdin().read_to_end(&mut input).map_err(|e| e.to_string())?;
        let output = if smudge {
            let (plain, reason) = seal_filter::smudge(ci_db::key().ok().as_ref(), &input);
            if let Some(reason) = reason {
                eprintln!("wf perf seal smudge: {reason}");
            }
            plain
        } else {
            seal_filter::clean(&ci_db::key()?, &input)?
        };
        std::io::stdout().write_all(&output).map_err(|e| e.to_string())
    };
    match step.as_str() {
        "clean" | "smudge" if options.is_empty() => Some(match filter(step == "smudge") {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("wf perf seal {step}: {error}");
                1
            }
        }),
        "open" => {
            let [path] = options else { return None };
            let outcome = || -> Result<bool, String> {
                let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
                if !seal_filter::is_sealed(&bytes) {
                    return Ok(false);
                }
                let (plain, reason) = seal_filter::smudge(Some(&ci_db::key()?), &bytes);
                if let Some(reason) = reason {
                    return Err(format!("{path}: {reason}"));
                }
                std::fs::write(path, plain).map_err(|e| format!("{path}: {e}"))?;
                Ok(true)
            };
            Some(match outcome() {
                Ok(opened) => { println!("{}", json!({ "ok": true, "path": path, "opened": opened })); 0 }
                Err(error) => { println!("{}", json!({ "ok": false, "error": error })); 1 }
            })
        }
        "install" => {
            let parsed = parse_spec(options, &spec)?;
            let path = parsed.val("path").unwrap_or(frame_history::DATABASE);
            let result = seal_filter::install(&wf_kit::root::repo_root(), parsed.val("wf").unwrap_or(seal_filter::IN_REPO_WF), path)
                .map(|()| json!({ "ok": true, "path": path, "filter": seal_filter::FILTER }));
            Some(match result {
                Ok(done) => { println!("{done}"); 0 }
                Err(error) => { println!("{}", json!({ "ok": false, "error": error })); 1 }
            })
        }
        _ => None,
    }
}

fn share_history(path: &std::path::Path) -> Result<usize, String> {
    use wf_bucket::{ci_db, frame_history};
    let attempt = || {
        let work = ci_db::Working::fetch()?;
        let shared = frame_history::copy(&work.path, path, true)?;
        if shared > 0 {
            work.publish("ci db: share local frame benchmarks")?;
        }
        Ok(shared)
    };
    let mut result = attempt();
    for _ in 0..2 {
        if !result.as_ref().is_err_and(|error: &String| error.contains("changed while preparing the update")) {
            break;
        }
        result = attempt();
    }
    result
}

fn sync_history(path: &std::path::Path) -> Result<Value, String> {
    let ids = wf_bucket::frame_history::ci_run_ids(path, "android")?;
    let known: std::collections::BTreeSet<_> = ids.iter().map(String::as_str).collect();
    // Runs before the rename (10-day retention) still hold their artifact under the old name.
    let mut artifacts = Vec::new();
    for name in ["android-performance", "redroid-performance"] {
        let listing = waits::output(Command::new("gh").args(["api", &format!("repos/{{owner}}/{{repo}}/actions/artifacts?name={name}&per_page=50")]), std::time::Duration::from_secs(600)).map_err(|e| e.to_string())?;
        if !listing.status.success() {
            return Err(format!("cannot list benchmark artifacts: {}", String::from_utf8_lossy(&listing.stderr).trim()));
        }
        let catalog: Value = serde_json::from_slice(&listing.stdout).map_err(|e| e.to_string())?;
        artifacts.extend(catalog["artifacts"].as_array().cloned().into_iter().flatten().map(|a| (name, a)));
    }
    let mut runs = std::collections::BTreeSet::new();
    let (mut added, mut unavailable) = (0, Vec::new());
    for (name, artifact) in artifacts.iter().filter(|(_, item)| item["expired"] == false) {
        let Some(id) = artifact["workflow_run"]["id"].as_u64().map(|id| id.to_string()) else { continue };
        if known.contains(id.as_str()) || !runs.insert(id.clone()) {
            continue;
        }
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let downloaded = waits::output(Command::new("gh").args(["run", "download", &id, "--name", name, "--dir"]).arg(dir.path()), std::time::Duration::from_secs(600)).map_err(|e| e.to_string())?;
        let result = downloaded.status.success().then(|| std::fs::read(dir.path().join("frames.json")).ok()).flatten()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        match result.filter(|report| report["ok"] == true) {
            Some(report) => {
                let profile = report["env"]["profile"].as_str().unwrap_or("sdk-emulator-480x1040-60hz");
                added += wf_bucket::frame_history::import(path, &report, Some(&id), Some(profile))?;
            }
            None => unavailable.push(id),
        }
    }
    Ok(json!({ "rowsAdded": added, "runsWithoutMeasurements": unavailable }))
}

fn renders(args: &[String]) -> Option<i32> {
    let parsed = parse_spec(args, &RENDER_OPTIONS)?;
    let skin = parsed.val("skin").unwrap_or("tamagui");
    if !["tamagui", "orca"].contains(&skin) {
        eprintln!("--skin must be tamagui or orca");
        return Some(2);
    }
    if let Some(journey) = parsed.val("journey") {
        if journey != "tamil-review" {
            eprintln!("--journey must be tamil-review");
            return Some(2);
        }
        let result = review_renders(skin, parsed.val("out"));
        return Some(match result {
            Ok(report) => {
                if !args.iter().any(|arg| arg == "--json") {
                    println!("{report}");
                }
                wf_kit::json_mode::set_result(report);
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        });
    }
    if parsed.val("out").is_some() {
        eprintln!("--out requires --journey tamil-review");
        return Some(2);
    }
    let root = wf_kit::root::repo_root();
    let report_dir = parsed.val("report").map(|_| tempfile::tempdir()).transpose().map_err(|e| {
        eprintln!("cannot create temp dir for report: {e}");
    }).ok()?;
    let jsonl = report_dir.as_ref().map(|d| d.path().join("screens.jsonl"));
    let mut failed = Vec::new();
    for package in RENDER_PACKAGES {
        let mut cmd = Command::new("pnpm");
        cmd.current_dir(&root)
            .args([
                "--filter",
                package,
                "--fail-if-no-match",
                "exec",
                "vitest",
                "run",
            ])
            .args([
                "--config",
                "vitest.flow.config.ts",
                "--configLoader",
                "runner",
                "renderBudgets.flow.test.tsx",
            ])
            .env("FLOW_SKIN", skin);
        if let Some(path) = &jsonl {
            cmd.env("WF_REACT_BUDGETS_REPORT", path);
        }
        let status = waits::status(&mut cmd, std::time::Duration::from_secs(1800));
        match status {
            Ok(status) if status.success() => {}
            Ok(_) => failed.push(*package),
            Err(error) => {
                eprintln!("cannot run pnpm: {error}");
                return Some(1);
            }
        }
    }
    if !failed.is_empty() {
        eprintln!("render budgets failed in {}", failed.join(", "));
        return Some(1);
    }
    let mut screen_count = 0usize;
    if let (Some(dest), Some(src)) = (parsed.val("report"), &jsonl) {
        let mut screens = Vec::new();
        if let Ok(raw) = std::fs::read_to_string(src) {
            for line in raw.lines().filter(|l| !l.trim().is_empty()) {
                if let Ok(row) = serde_json::from_str::<Value>(line) {
                    screens.push(row);
                }
            }
        }
        screen_count = screens.len();
        let doc = json!({
            "schemaVersion": 1,
            "kind": "screens",
            "skin": skin,
            "screens": screens,
        });
        if let Some(parent) = std::path::Path::new(dest).parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = std::fs::write(dest, serde_json::to_string_pretty(&doc).unwrap_or_default() + "\n") {
            eprintln!("cannot write render report {dest}: {error}");
            return Some(1);
        }
    }
    if let Some(report) = parsed.val("report") {
        wf_kit::json_mode::set_result(json!({ "skin": skin, "packages": RENDER_PACKAGES, "report": report, "screens": screen_count }));
    } else {
        wf_kit::json_mode::set_result(json!({ "skin": skin, "packages": RENDER_PACKAGES }));
    }
    Some(0)
}

fn review_renders(skin: &str, output: Option<&str>) -> Result<Value, String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let report = temp.path().join("review-performance.json");
    let status = waits::status(Command::new("pnpm")
        .current_dir(wf_kit::root::repo_root())
        .args(["--dir", "frontend/mla-tamagui", "exec", "vitest", "run"])
        .args(["--config", "vitest.flow.config.ts", "--configLoader", "runner"])
        .arg("features/tamil-writing/ui/__tests__/reviewPerformance.flow.test.tsx")
        .env("FLOW_SKIN", skin)
        .env("WF_REACT_PERF_REPORT", &report), std::time::Duration::from_secs(1800)).map_err(|error| format!("cannot run pnpm: {error}"))?;
    if !status.success() {
        return Err(format!("Tamil Review benchmark exited with {status}"));
    }
    let bytes = std::fs::read(report).map_err(|error| format!("cannot read Tamil Review report: {error}"))?;
    let data = serde_json::from_slice(&bytes).map_err(|error| format!("invalid Tamil Review report: {error}"))?;
    if let Some(path) = output {
        std::fs::write(path, bytes).map_err(|error| format!("cannot write {path}: {error}"))?;
    }
    Ok(data)
}
