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
        "seal" => seal(options),
        "renders" => wf_kit::json_mode::run(options, renders),
        _ => None,
    }
}

fn history(args: &[String]) -> Option<i32> {
    use wf_bucket::{ci_db, frame_history};
    let parsed = parse_spec(args, &Spec {
        values: &["import", "ci-run", "profile"],
        flags: &["sync", "share"],
        positional: Positional::None,
        ..Spec::NONE
    })?;
    let operation = || -> Result<Value, String> {
        let path = frame_history::database_path().ok_or("frame history is disabled")?;
        let conn = ci_db::open_ledger(&path)?;
        let imported = match parsed.val("import") {
            Some(file) => {
                let report = serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                frame_history::import(&conn, &report, parsed.val("ci-run"), parsed.val("profile"))?
            }
            None if parsed.val("ci-run").is_some() || parsed.val("profile").is_some() => return Err("--ci-run and --profile require --import".into()),
            None => 0,
        };
        let shared = if parsed.flag("share") { share_history(&path)? } else { 0 };
        let sync = if parsed.flag("sync") { sync_history(&conn)? } else { Value::Null };
        let rows = ci_db::query(&conn, "SELECT SOURCE, PLATFORM, PROFILE, COUNT(*) AS METRICS, COUNT(DISTINCT RUN_KEY) AS RUNS FROM APP_FRAME_METRICS GROUP BY SOURCE, PLATFORM, PROFILE ORDER BY SOURCE, PLATFORM, PROFILE")?;
        Ok(json!({ "ok": true, "database": path, "imported": imported, "sync": sync, "shared": shared, "series": rows }))
    };
    match operation() {
        Ok(result) => { println!("{result}"); Some(0) }
        Err(error) => { println!("{}", json!({ "ok": false, "error": error })); Some(1) }
    }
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
        let shared = frame_history::copy(&work.connect()?, path, true)?;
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

fn sync_history(conn: &wf_bucket::ci_db::Connection) -> Result<Value, String> {
    let rows = wf_bucket::ci_db::query(conn, "SELECT DISTINCT CI_RUN FROM APP_FRAME_METRICS WHERE CI_RUN IS NOT NULL")?;
    let known: std::collections::BTreeSet<_> = rows.iter().filter_map(|row| row["CI_RUN"].as_str()).collect();
    let listing = Command::new("gh").args(["api", "repos/{owner}/{repo}/actions/artifacts?name=redroid-performance&per_page=50"]).output().map_err(|e| e.to_string())?;
    if !listing.status.success() {
        return Err(format!("cannot list benchmark artifacts: {}", String::from_utf8_lossy(&listing.stderr).trim()));
    }
    let catalog: Value = serde_json::from_slice(&listing.stdout).map_err(|e| e.to_string())?;
    let mut runs = std::collections::BTreeSet::new();
    let (mut added, mut unavailable) = (0, Vec::new());
    for artifact in catalog["artifacts"].as_array().into_iter().flatten().filter(|item| item["expired"] == false) {
        let Some(id) = artifact["workflow_run"]["id"].as_u64().map(|id| id.to_string()) else { continue };
        if known.contains(id.as_str()) || !runs.insert(id.clone()) {
            continue;
        }
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let downloaded = Command::new("gh").args(["run", "download", &id, "--name", "redroid-performance", "--dir"]).arg(dir.path()).output().map_err(|e| e.to_string())?;
        let result = downloaded.status.success().then(|| std::fs::read(dir.path().join("frames.json")).ok()).flatten()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        match result.filter(|report| report["ok"] == true) {
            Some(report) => {
                let profile = report["env"]["profile"].as_str().unwrap_or("redroid-14-x64-guest-720x1280-60hz");
                added += wf_bucket::frame_history::import(conn, &report, Some(&id), Some(profile))?;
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
        let status = cmd.status();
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
    let status = Command::new("pnpm")
        .current_dir(wf_kit::root::repo_root())
        .args(["--dir", "frontend/mla-tamagui", "exec", "vitest", "run"])
        .args(["--config", "vitest.flow.config.ts", "--configLoader", "runner"])
        .arg("features/tamil-writing/ui/__tests__/reviewPerformance.flow.test.tsx")
        .env("FLOW_SKIN", skin)
        .env("WF_REACT_PERF_REPORT", &report)
        .status().map_err(|error| format!("cannot run pnpm: {error}"))?;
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
