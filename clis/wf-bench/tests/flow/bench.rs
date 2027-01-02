//! `wf bench`: timing a CLI binary, listing and comparing the committed app-bench suites, and running them (the build suite
//! and the A/B against a stub `pnpm` that plays `expo export`; the
//! browser suites in a real Chromium are `integration/bench.rs`).
use crate::support::{create_stub, run_wf, RunOpts};
use crate::lab::{committed, median, readings, Lab, WEB_SCRIPT};
use regex::Regex;
use serde_json::{json, Value};
use std::process::Command;

#[test]
fn repo_bench_cli_times_every_startup_target_of_a_binary_and_counts_the_repository_s_footprint() {
    let dir = tempfile::Builder::new().prefix("wf-flow-bench-cli-").tempdir().unwrap();
    let subject = dir.path().join("subject");
    // `--help` fails, every other target succeeds
    create_stub(&subject, "for a in \"$@\"; do [ \"$a\" = \"--help\" ] && exit 3; done\nexit 0");
    let subject_path = subject.display().to_string();
    let bench = |args: &[&str]| {
        let mut full = vec!["bench", "cli", "--no-footprint"];
        full.extend_from_slice(args);
        run_wf(&full, &RunOpts::default().cwd(dir.path()).env("WF_BIN", &subject_path))
    };
    let row = |target: &str, runs: usize, failures: usize| Regex::new(&format!(r"^{} \| {runs} \| [\d.]+ \| [\d.]+ \| [\d.]+ \| [\d.]+ \| [\d.]+ \| {failures}$", regex::escape(target))).unwrap();
    let startup = [("--version", 0), ("--help", 2), ("secret --help", 2), ("rca ask --help", 2), ("ci plan --help", 2), ("check --help", 2)];

    // When a binary is benched twice per target, Then one row per startup target reports its timings and counts its failures
    let r = bench(&["--runs", "2"]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    let lines: Vec<&str> = r.stdout.split('\n').collect();
    assert!(lines[0].starts_with(&format!("bin: {subject_path}")));
    assert_eq!(lines[1], "target | runs | first ms | median ms | max ms | median RSS MB | max RSS MB | failures");
    for (i, (target, failures)) in startup.into_iter().enumerate() {
        assert!(row(target, 2, failures).is_match(lines[2 + i]), "line {}: {:?}", 2 + i, lines[2 + i]);
    }
    assert_eq!(lines.len(), 9);
    assert!(!r.stdout.contains("node_modules files"));

    // Given --live, Then the network and VM targets come after the startup ones
    let r = bench(&["--runs", "1", "--live"]);
    let targets: Vec<&str> = r.stdout.split('\n').skip(2).map(|l| l.split(" | ").next().unwrap()).collect();
    let at = |name: &str| targets.iter().position(|t| *t == name).unwrap_or_else(|| panic!("no {name} in {targets:?}"));
    assert!(at("rca ask --stats") > at("check --help"));

    // Given --out, Then the JSON report holds every target without a footprint
    let out = dir.path().join("report.json");
    assert_eq!(bench(&["--runs", "1", "--out", &out.display().to_string()]).exit_code, 0);
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(report["bin"], subject_path);
    let argvs: Vec<String> = report["results"].as_array().unwrap().iter().map(|x| x["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect::<Vec<_>>().join(" ")).collect();
    assert_eq!(argvs, startup.map(|(t, _)| t.to_string()));
    assert_eq!((report["results"][0]["runs"].clone(), report["results"][0]["failures"].clone(), report["results"][1]["failures"].clone()), (1.into(), 0.into(), 1.into()));
    assert!(report.get("footprint").is_none());

    // Given a bad --runs or a binary that does not exist, Then it fails instead of reporting made-up numbers
    let r = bench(&["--runs", "0"]);
    assert!(r.exit_code == 1 && r.stderr.contains("--runs must be a positive integer, got: 0"), "{}", r.stderr);
    assert_ne!(run_wf(&["bench", "cli", "--runs", "1"], &RunOpts::default().cwd(dir.path()).env("WF_BIN", &dir.path().join("missing").display().to_string())).exit_code, 0);

    // Given a tree with a bundle and node_modules, When the footprint is counted, Then the bundle size and the entry count are reported
    let tree = dir.path().join("tree");
    std::fs::create_dir_all(tree.join("clis/alpha/bundle")).unwrap();
    std::fs::write(tree.join("clis/alpha/bundle/index.js"), vec![b'x'; 1024 * 1024]).unwrap();
    std::fs::create_dir_all(tree.join("clis/beta/src")).unwrap();
    std::fs::create_dir_all(tree.join("node_modules/pkg/lib")).unwrap();
    std::fs::write(tree.join("node_modules/pkg/lib/a.js"), "").unwrap();
    std::fs::write(tree.join("node_modules/pkg/package.json"), "").unwrap();
    let r = run_wf(&["bench", "cli", "--runs", "1"], &RunOpts::default().cwd(&tree).env("WF_BIN", "true"));
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    // pkg, pkg/lib, pkg/lib/a.js, pkg/package.json
    assert!(r.stdout.contains("bundle alpha/index.js: 1.00 MB\n") && !r.stdout.contains("beta") && r.stdout.ends_with("node_modules files: 4\n"), "{}", r.stdout);
}

const SUITES: [&str; 5] = ["build", "frames", "memory", "runtime", "startup"];

/// The commit of a suite's initial baseline, or none while a suite has been listed and not yet measured (`frames`).
fn initial_of(suite: &str) -> Option<String> {
    let file = wf_testkit::repo_root().join("clis/app-bench/baselines").join(format!("{suite}.json"));
    let baseline: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    baseline["initial"]["commit"].as_str().map(|c| c[..9].to_string())
}

fn suite_metrics(suite: &str) -> Vec<String> {
    committed("scenarios", suite)["metrics"].as_object().unwrap().keys().cloned().collect()
}

#[test]
fn repo_bench_lists_and_compares_the_committed_suites_against_their_baselines() {
    let bench = |args: &[&str]| {
        let mut full = vec!["bench"];
        full.extend_from_slice(args);
        run_wf(&full, &RunOpts::default().clean_env())
    };

    // When the suites are listed, Then each shows its metrics and the commit of its initial baseline
    let r = bench(&["list"]);
    assert_eq!(r.exit_code, 0);
    let expected: Vec<String> = SUITES.iter().map(|s| format!("{s}: {} | initial {}", suite_metrics(s).join(", "), initial_of(s).unwrap_or_else(|| "none".into()))).collect();
    assert_eq!(r.stdout.trim_end().split('\n').map(str::to_string).collect::<Vec<_>>(), expected);

    // When all are compared, Then every metric of every suite gets one verdict line under its suite's header, and the exit code follows the verdicts
    let r = bench(&["compare"]);
    let out = r.stdout.trim_end().to_string();
    let lines: Vec<&str> = out.split('\n').collect();
    let header = Regex::new(r"^(PASS|FAIL) ").unwrap();
    let headers: Vec<&&str> = lines.iter().filter(|l| header.is_match(l)).collect();
    // a suite with no baseline yet fails with a header that says so and no metric lines
    let compared: Vec<&str> = SUITES.iter().copied().filter(|s| initial_of(s).is_some()).collect();
    assert_eq!(headers.iter().map(|l| l.split(' ').nth(1).unwrap()).collect::<Vec<_>>(), SUITES);
    for header in &headers {
        let suite = header.split(' ').nth(1).unwrap();
        let wanted = if compared.contains(&suite) { "(current vs initial baseline)".to_string() } else { "(no baseline recorded; run the suite with --record initial)".to_string() };
        assert!(header.ends_with(&wanted) && (compared.contains(&suite) || header.starts_with("FAIL")), "{header}");
    }
    let all: Vec<String> = compared.iter().flat_map(|s| suite_metrics(s)).collect();
    assert_eq!(lines.len(), headers.len() + all.len());
    for m in &all {
        assert!(lines.iter().any(|l| Regex::new(&format!(r"^  \S+\s+{}\s+ref=", regex::escape(m))).unwrap().is_match(l)), "no verdict line for {m}");
    }
    assert_eq!(r.exit_code, if headers.iter().all(|l| l.starts_with("PASS")) { 0 } else { 1 });

    // Given one suite, Then ratios have three decimals and a dash for a zero reference; --budgets says so in the header
    let r = bench(&["compare", "--suite", "memory"]);
    assert!(Regex::new(r"^(PASS|FAIL) memory \(current vs initial baseline\)\n").unwrap().is_match(&r.stdout), "{}", r.stdout);
    assert!(Regex::new(r"(?m) x\d+\.\d{3}(\s|$)").unwrap().is_match(&r.stdout) && Regex::new(r"(?m) x-(\s|$)").unwrap().is_match(&r.stdout) && !r.stdout.contains("build"));
    assert!(Regex::new(r"^(PASS|FAIL) runtime \(current vs initial baseline, budgets on\)\n").unwrap().is_match(&bench(&["compare", "--suite=runtime", "--budgets"]).stdout));

    // Given an unknown suite, Then it exits 1 naming it with nothing on stdout
    let r = bench(&["compare", "--suite", "nope"]);
    assert_eq!((r.exit_code, r.stdout.as_str(), r.stderr.as_str()), (1, "", "unknown suite: nope\nwf: unknown suite: nope\n\n"));

    // Given --help or -h, Then the usage prints and it exits 0; with no command the usage goes to stdout and it exits 1
    for flag in ["--help", "-h"] {
        let r = bench(&[flag]);
        assert!(r.exit_code == 0 && r.stdout.starts_with("wf bench <command> [options]\n\nCommands:\n") && r.stdout.contains("  list                       Show suites"), "{flag}");
    }
    let r = bench(&[]);
    assert_eq!((r.exit_code, r.stderr.as_str()), (1, "wf: passthrough command failed with exit code 1\n"));
    assert!(r.stdout.starts_with("wf bench <command> [options]\n"));
}

#[test]
fn repo_bench_runs_the_build_suite_from_the_export_records_baselines_once_and_flags_regressions() {
    let lab = Lab::new();

    // Given a stub expo export, When the build suite runs twice for web and iOS, Then each metric comes from the export's log and output
    lab.scenario("build", json!({ "cwd": lab.app_rel, "platform": "web", "env": {}, "platforms": ["web", "ios"] }), 3);
    let r = lab.bench(&["build", "--runs", "2"], &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert!(Regex::new(r"^build: 2 run\(s\) at [0-9a-f]{9}$").unwrap().is_match(r.stdout.lines().next().unwrap()), "{}", r.stdout);
    let m = readings(&r.stdout);
    for (name, value, unit) in [("webModuleCount", 120.0, "modules"), ("tamaguiPluginMs", 1600.0, "ms"), ("metroBundleMs", 143.0, "ms"), ("jsBytesRaw", WEB_SCRIPT.len() as f64, "bytes"), ("iosModuleCount", 90.0, "modules"), ("iosBundleMs", 800.0, "ms"), ("iosBundleBytes", 4096.0, "bytes")] {
        assert_eq!((median(&m, name), m[name].unit.as_str()), (value, unit), "{name}");
    }
    let gzip = Command::new("gzip").arg("-c").arg(lab.root.path().join("entry.js")).output().unwrap().stdout.len() as f64;
    // another deflate implementation: the size of a 57-byte script may differ by a few bytes
    assert!((median(&m, "jsBytesGzip") - gzip).abs() <= 16.0);
    for name in ["coldExportMs", "warmExportMs", "iosColdExportMs", "iosWarmExportMs"] {
        assert!(m[name].unit == "ms" && m[name].median > 0.0, "{name}");
    }

    // Given no baseline, Then a current record is refused, an initial one is written for both blocks, and a second initial is refused
    lab.scenario("build", json!({ "cwd": lab.app_rel, "platform": "web", "env": {} }), 1);
    let r = lab.bench(&["build", "--runs", "1", "--record", "current"], &[]);
    assert!(r.exit_code != 0 && r.stderr.contains("record the initial baseline for build before a current one") && !lab.baseline("build").exists(), "{}", r.stderr);
    let first = lab.bench(&["build", "--runs", "1", "--record", "initial"], &[]);
    assert_eq!(first.exit_code, 0, "{}", first.stderr);
    let written = std::fs::read_to_string(lab.baseline("build")).unwrap();
    let file: Value = serde_json::from_str(&written).unwrap();
    assert_eq!((file["suite"].clone(), file["initial"]["runs"].clone(), file["initial"]["metrics"]["webModuleCount"]["values"].clone()), (json!("build"), json!(1), json!([120])));
    assert!(Regex::new(r"^[0-9a-f]{40}$").unwrap().is_match(file["initial"]["commit"].as_str().unwrap()));
    assert_eq!(file["current"], file["initial"]);
    let second = lab.bench(&["build", "--runs", "1", "--record", "initial"], &[]);
    assert!(second.exit_code != 0 && second.stderr.contains("baseline for build already has an initial block; it is never overwritten"), "{}", second.stderr);
    assert_eq!(std::fs::read_to_string(lab.baseline("build")).unwrap(), written);

    // Given a baseline far better than the result, Then a regression is reported and wf exits 1
    lab.pin("build", "webModuleCount", 10.0);
    let r = lab.bench(&["build", "--runs", "1"], &[]);
    assert_eq!(r.exit_code, 1);
    assert!(Regex::new(r"(?m)^FAIL build \(result vs current baseline\)$").unwrap().is_match(&r.stdout), "{}", r.stdout);
    assert!(Regex::new(r"regressed\s+webModuleCount\s+ref=10 now=120 x12\.000 worse than 10 beyond \d+%").unwrap().is_match(&r.stdout), "{}", r.stdout);
    // and recording both replaces the current block, keeps the initial one, and does not fail the run
    assert_eq!(lab.bench(&["build", "--runs", "1", "--record", "both"], &[]).exit_code, 0);
    let both: Value = serde_json::from_str(&std::fs::read_to_string(lab.baseline("build")).unwrap()).unwrap();
    assert_eq!((both["initial"]["metrics"]["webModuleCount"]["median"].as_f64(), both["current"]["metrics"]["webModuleCount"]["median"].as_f64()), (Some(10.0), Some(120.0)));

    // Given the metric marked not gated, Then a worse result is information, not a regression
    let path = lab.data.join("scenarios/build.json");
    let mut scenario: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    scenario["metrics"]["webModuleCount"]["gate"] = json!(false);
    scenario["metrics"]["webModuleCount"]["gateNote"] = json!("its initial was read by another tool");
    std::fs::write(&path, scenario.to_string()).unwrap();
    lab.pin("build", "webModuleCount", 10.0);
    let r = lab.bench(&["build", "--runs", "1"], &[]);
    assert!(!r.stdout.contains("regressed   webModuleCount"), "{}", r.stdout);
    assert!(Regex::new(r"info\s+webModuleCount\s+ref=10 now=120 x12\.000 not gated: its initial was read by another tool").unwrap().is_match(&r.stdout), "{}", r.stdout);

    // Given a candidate arm that exports slower, When two A/B pairs run, Then the arms alternate and the candidate won no pair
    let r = lab.bench(&["ab", "--env", "STUB_CANDIDATE=1", "--env", "CANDIDATE_SLOW=1", "--pairs", "2"], &[]);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    let arm = Regex::new(r"^ {2}(baseline|candidate) [\d.]+ s$").unwrap();
    assert_eq!(r.stdout.lines().filter(|l| arm.is_match(l)).map(|l| l.trim().split(' ').next().unwrap()).collect::<Vec<_>>(), ["baseline", "candidate", "baseline", "candidate"]);
    assert!(Regex::new(r"(?m)^ab web: baseline median [\d.]+ s, candidate median [\d.]+ s, ratio [\d.]+, candidate faster in 0 of 2 pairs$").unwrap().is_match(&r.stdout), "{}", r.stdout);
    // and without --env the candidate arm is refused
    let r = lab.bench(&["ab", "--pairs", "1"], &[]);
    assert!(r.exit_code == 1 && r.stderr.contains("ab needs --env KEY=VALUE for the candidate arm"), "{}", r.stderr);
}


#[test]
fn repo_bench_frames_reads_jank_and_memory_growth_from_an_android_device() {
    let dir = tempfile::Builder::new().prefix("wf-flow-bench-frames-").tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(data.join("scenarios")).unwrap();
    std::fs::write(
        data.join("scenarios/frames.json"),
        json!({
            "suite": "frames", "runs": 1,
            "params": { "settleMs": 0, "swipeMs": 10, "scrollsPerRoute": 1, "routes": ["/"], "loop": { "a": "/a", "b": "/b", "cycles": 2, "warmup": 1 }, "android": { "package": "app.test" }, "reviewSettleMs": 0, "reviewCooldownMs": 0 },
            "metrics": { "android.jankyPct": { "better": "lower", "tolerance": 0.3, "scope": "device" } }
        }).to_string(),
    ).unwrap();
    // A device that rendered 200 frames, 10 of them janky, and whose app grows by 2 MiB of PSS per meminfo read
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let counter = dir.path().join("reads");
    create_stub(&bin.join("adb"), &format!(
        "case \"$*\" in\n*gfxinfo*reset*) ;;\n*gfxinfo*) printf 'Total frames rendered: 200\\nJanky frames: 10 (5.00%%)\\n50th percentile: 6ms\\n90th percentile: 9ms\\n95th percentile: 12ms\\n99th percentile: 40ms\\n';;\n*meminfo*) echo x >> {c}; n=$(wc -l < {c}); printf '           TOTAL PSS:   %s            TOTAL RSS: 1\\n' $((100000 + n * 2048));;\nesac",
        c = counter.display()
    ));
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let history = dir.path().join("history.sqlite");
    let opts = RunOpts::default().env("WF_APP_BENCH_DIR", &data.display().to_string()).env("PATH", &path)
        .env("WF_PERFORMANCE_DB", history.to_str().unwrap()).env("GITHUB_ACTIONS", "false");

    // When the frames suite runs against the stub device, Then the janky share and the loop's memory growth are reported
    let r = run_wf(&["bench", "frames", "--platform", "android", "--device", "emu-1", "--url", "exp://x"], &opts);
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("android.jankyPct") && r.stdout.contains("median 5 percent"), "{}", r.stdout);
    assert!(r.stdout.contains("android.loopGrowthBytes") && r.stdout.contains("median 2097152 bytes"), "{}", r.stdout);

    // Given no device, Then it names the missing option instead of measuring nothing
    let r = run_wf(&["bench", "frames", "--platform", "android", "--url", "exp://x"], &opts);
    assert_ne!(r.exit_code, 0);
    assert!(r.stderr.contains("set device"), "{}", r.stderr);

    // Given a successful shared journey, When one sampled run follows a warmup, Then only the sampled frames and memory are reported.
    let phases = dir.path().join("phases");
    create_stub(&bin.join("wf"), &format!("for arg in \"$@\"; do case \"$arg\" in phase=*) echo \"$arg\" >> '{}';; esac; done", phases.display()));
    let args = ["bench", "frames", "--platform", "android", "--device", "emu-1", "--url", "exp://x", "--journey", "tamil-review", "--json"];
    let measured = run_wf(&args, &opts);
    assert_eq!(measured.exit_code, 0, "{}", measured.stderr);
    let report: Value = serde_json::from_str(measured.stdout.trim()).unwrap();
    assert_eq!(report["env"]["discardedWarmups"], 1);
    assert_eq!(report["metrics"]["android.frames"]["values"], json!([200]));
    assert_eq!(report["memorySamplesBytes"][0].as_array().unwrap().len(), 6);
    assert_eq!(report["history"]["rowsAdded"], 7);
    let query = ci_database::frame_history::FrameQuery { metrics: vec!["android.frames".into()], ..Default::default() };
    let points = ci_database::frame_history::trend(&[&history], &query).unwrap();
    assert_eq!(points.iter().map(|p| (p.run.source.as_str(), p.metric.median)).collect::<Vec<_>>(), [("local", 200.0)]);
    assert_eq!(std::fs::read_to_string(&phases).unwrap().matches("phase=scroll").count(), 2);

    let baseline = dir.path().join("baseline.json");
    std::fs::write(&baseline, &measured.stdout).unwrap();
    let mut args = args.to_vec();
    args.extend(["--baseline", baseline.to_str().unwrap()]);
    let compared = run_wf(&args, &opts);
    assert_eq!(compared.exit_code, 0, "{}", compared.stderr);
    let report: Value = serde_json::from_str(compared.stdout.trim()).unwrap();
    let metrics = report["comparison"]["metrics"].as_array().unwrap();
    assert!(metrics.iter().any(|metric| metric["metric"] == "android.frames" && metric["delta"].as_f64() == Some(0.0)));

    // Given an app that sends its spans to a receiver's port, When the journey runs with that port, Then the run keeps the spans beside its recordings
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string();
    let span = json!({ "traceId": "a".repeat(32), "spanId": "b".repeat(16), "name": "ui.lcp", "startTimeUnixNano": "1", "endTimeUnixNano": "9" });
    let body = json!({ "resourceSpans": [{ "scopeSpans": [{ "spans": [span] }] }] });
    create_stub(&bin.join("wf"), &format!("curl -sf -H 'Content-Type: application/json' -d '{body}' http://127.0.0.1:{port}/v1/traces"));
    let out = dir.path().join("out");
    let traced = run_wf(&[&args[..args.len() - 2], &["--out", out.to_str().unwrap(), "--spans", &port]].concat(), &opts);
    assert_eq!(traced.exit_code, 0, "{}", traced.stderr);
    let report: Value = serde_json::from_str(traced.stdout.trim()).unwrap();
    assert_eq!((report["spans"]["count"].clone(), report["metrics"]["android.frames"]["values"].clone()), (json!(1), json!([200])), "{report}");
    assert!(out.join("spans.sqlite").is_file());
}
