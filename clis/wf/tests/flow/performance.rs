//! The public performance options, with a deterministic OTLP workload standing in for Cargo.
use crate::support::{create_stub, run_wf, spawn_wf, wait_until, RunOpts};
use serde_json::Value;

#[test]
fn given_a_baseline_when_later_spans_slow_or_disappear_then_the_option_fails_and_history_merges_once() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let scenarios = root.join("clis/app-bench/scenarios");
    std::fs::create_dir_all(&scenarios).unwrap();
    std::fs::write(scenarios.join("rca-hosts-trace.json"), r#"{"suite":"fixture","min_samples":1,"p95_ms":{"read":100}}"#).unwrap();
    create_stub(&root.join("cargo"), r#"set -eu
case "$*" in *"--test integration performance::"*) ;; *) exit 2 ;; esac
[ "$MS" = absent ] && exit 0
exec python3 - <<'PY'
import json,os,urllib.request
span = dict(traceId="a"*32, spanId="b"*16, name="read", startTimeUnixNano="1", endTimeUnixNano=str(1+int(os.environ["MS"])*1000000), kind=3, attributes=[dict(key="screen", value=dict(stringValue="home"))])
body = {"resourceSpans":[{"scopeSpans":[{"spans":[span]}]}]}
urllib.request.urlopen(urllib.request.Request(os.environ["OTEL_EXPORTER_OTLP_TRACES_ENDPOINT"],json.dumps(body).encode(),{"Content-Type":"application/json"})).read()
PY"#);
    let db = root.join("samples.sqlite");
    let opts = RunOpts::default().bin_dir(root).cwd(root);
    let args = ["test", "run", "--performance", "--db", db.to_str().unwrap()];
    let measure = |ms| run_wf(&args, &opts.clone().env("MS", ms));
    let first = measure("10");
    assert_eq!(first.exit_code, 0, "{}", first.stderr);
    let slow = measure("16");
    assert_eq!(slow.exit_code, 1);
    assert_eq!(serde_json::from_str::<Value>(&slow.stdout).unwrap()["metrics"][0]["budget_ms"], 15.0);
    let absent = measure("absent");
    assert_eq!(absent.exit_code, 1);
    assert_eq!(serde_json::from_str::<Value>(&absent.stdout).unwrap()["metrics"][0]["samples"], 0);
    // A fixture can set a minimum measurable change for sub-millisecond operations.
    std::fs::write(scenarios.join("rca-hosts-trace.json"), r#"{"suite":"fixture","min_samples":1,"p95_ms":{"read":100},"min_change_ms":{"read":7}}"#).unwrap();
    assert_eq!(measure("16").exit_code, 0);
    assert_eq!(measure("18").exit_code, 1);
    let merged = root.join("merged.sqlite");
    let import = run_wf(&["test","run","--performance","--db",merged.to_str().unwrap(),"--merge",args[4],"--merge",args[4]], &opts);
    assert_eq!(import.exit_code, 0, "{}", import.stderr);
    assert_eq!(serde_json::from_str::<Value>(&import.stdout).unwrap()["runs"], 5);
    let stored = std::process::Command::new("python3").args(["-c", "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute(\"SELECT kind, attributes FROM span_attributes\").fetchone())", merged.to_str().unwrap()]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&stored.stdout).trim(), r#"(3, '{"screen": "home"}')"#);
    let html = root.join("report.html");
    let generated = run_wf(&["test","run","--performance","--db",merged.to_str().unwrap(),"--report",html.to_str().unwrap()], &RunOpts::default());
    assert_eq!(generated.exit_code, 0, "{}", generated.stderr);
    let counts: Value = serde_json::from_str(&generated.stdout).unwrap();
    assert_eq!((counts["runs"].as_u64(), counts["spans"].as_u64()), (Some(5), Some(4)));
    assert!(std::fs::read_to_string(html).unwrap().contains("Individual calls and spans"));
}

#[test]
fn given_a_normal_command_when_traced_then_stdout_and_failure_status_are_preserved() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");
    let opts = RunOpts::default().cwd(tmp.path()).env("WF_PERFORMANCE_DB", db.to_str().unwrap());
    let plain = run_wf(&["--version"], &opts);
    let traced = run_wf(&["--performance", "--version"], &opts);
    assert_eq!((traced.exit_code, traced.stdout), (0, plain.stdout), "{}", traced.stderr);
    assert!(traced.stderr.contains("cli.help"), "{}", traced.stderr);
    assert_eq!(run_wf(&["--performance", "unknown-command"], &opts).exit_code, 1);
}

#[test]
fn given_a_command_that_starts_programs_when_traced_then_each_program_is_a_span_inside_the_commands_span() {
    // Given an empty history
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("history.sqlite");

    // When a check that asks git for its files is traced
    let traced = run_wf(&["--performance", "check", "--hook-launcher"], &RunOpts::default().env("WF_PERFORMANCE_DB", db.to_str().unwrap()));
    assert_eq!(traced.exit_code, 0, "{}", traced.stderr);

    // Then git's run belongs to the command and names where it was started
    let query = "SELECT DISTINCT parent.name, child.name, source.caller_file FROM spans child JOIN spans parent ON parent.span_id = child.parent_id JOIN span_sources source ON source.span_id = child.span_id WHERE child.name = 'process.run.git' AND source.caller_file LIKE '%known.rs'";
    let stored = std::process::Command::new("python3").args(["-c", "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute(sys.argv[2]).fetchall())", db.to_str().unwrap(), query]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&stored.stdout).trim(), "[('cli.check', 'process.run.git', 'pipeline-architecture/src/infrastructure/known.rs')]");
}

#[test]
fn given_a_catalog_baseline_when_calls_slow_change_outcome_or_disappear_then_the_gate_distinguishes_each_case() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../wf-kit/src/infrastructure");
    let checked = std::process::Command::new("python3").arg("-c").arg(r#"
import sqlite3, sys
sys.path.insert(0, sys.argv[1])
from performance import SCHEMA
from performance_catalog import check
db = sqlite3.connect(':memory:')
db.executescript(SCHEMA)
entry = [('host.call','probe.call','host.call','')]
def measure(run, ms, outcomes, baseline=None):
    for i, outcome in enumerate(outcomes):
        key = run,'trace',str(i)
        db.execute('INSERT INTO spans VALUES(?,?,?,?,?,?,?)', (*key,None,'probe.call',0,int(ms*1e6)))
        db.execute('INSERT INTO span_results VALUES(?,?,?,?,?)', (*key,outcome,None))
    passed = check(db,run,(baseline,) if baseline else None,entry)
    return passed, db.execute('SELECT verdict FROM catalog WHERE run_id=?',(run,)).fetchone()[0]
assert measure('base',2,['ok']*5) == (True,'No comparable baseline')
assert measure('same',6,['ok']*5,'base') == (True,'Within limit')
assert measure('slow',11,['ok']*5,'base') == (False,'Exceeded')
assert measure('different',11,['refused']*5,'base') == (False,'Fewer successful calls')
assert measure('missing',2,['ok']*4,'base') == (False,'Incomplete')
"#).arg(source).output().unwrap();
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stderr));
}

#[test]
fn given_the_seal_filter_when_a_database_is_committed_then_git_holds_it_sealed_and_the_working_tree_stays_plain() {
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").arg("-C").arg(root).args(args)
            .env("CI_DB_KEY", "07".repeat(32)).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t")
            .output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    };
    git(&["init", "-q"]);
    let wf = crate::support::wf_binary();
    let installed = run_wf(&["perf", "seal", "install", "--path", "history.sqlite", "--wf", wf.to_str().unwrap()], &RunOpts::default().cwd(root));
    assert_eq!(installed.exit_code, 0, "{}", installed.stdout);
    let plain = b"SQLite format 3\0 spans spans spans".repeat(40);
    std::fs::write(root.join("history.sqlite"), &plain).unwrap();
    git(&["add", ".gitattributes", "history.sqlite"]);
    git(&["commit", "-q", "-m", "seal"]);
    let stored = git(&["show", "HEAD:history.sqlite"]);
    assert!(stored.starts_with(b"WFSEAL1\n") && stored != plain);
    assert_eq!(std::fs::read(root.join("history.sqlite")).unwrap(), plain);
    assert!(git(&["status", "--porcelain"]).is_empty(), "an unchanged database must not show as modified");
    std::fs::remove_file(root.join("history.sqlite")).unwrap();
    git(&["checkout", "--", "history.sqlite"]);
    assert_eq!(std::fs::read(root.join("history.sqlite")).unwrap(), plain);
}

#[test]
fn given_more_runs_than_the_cap_when_pruned_then_every_run_keeps_a_rollup_and_only_the_newest_keep_raw_spans() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let scenarios = root.join("clis/app-bench/scenarios");
    std::fs::create_dir_all(&scenarios).unwrap();
    std::fs::write(scenarios.join("rca-hosts-trace.json"), r#"{"suite":"fixture","min_samples":1,"p95_ms":{"read":100}}"#).unwrap();
    create_stub(&root.join("cargo"), r#"set -eu
exec python3 - <<'PY'
import json,os,urllib.request
span = dict(traceId="a"*32, spanId="b"*16, name="read", startTimeUnixNano="1", endTimeUnixNano=str(1+int(os.environ["MS"])*1000000), kind=1, attributes=[dict(key="screen", value=dict(stringValue="home"))])
body = {"resourceSpans":[{"scopeSpans":[{"spans":[span]}]}]}
urllib.request.urlopen(urllib.request.Request(os.environ["OTEL_EXPORTER_OTLP_TRACES_ENDPOINT"],json.dumps(body).encode(),{"Content-Type":"application/json"})).read()
PY"#);
    let db = root.join("samples.sqlite");
    let opts = RunOpts::default().bin_dir(root).cwd(root);
    for ms in ["10", "11", "12"] {
        let run = run_wf(&["test", "run", "--performance", "--db", db.to_str().unwrap()], &opts.clone().env("MS", ms));
        assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    }
    let pruned = run_wf(&["test", "run", "--performance", "--db", db.to_str().unwrap(), "--prune", "--keep-runs", "1"], &opts);
    assert_eq!(pruned.exit_code, 0, "{}", pruned.stderr);
    let counts: Value = serde_json::from_str(&pruned.stdout).unwrap();
    assert_eq!((counts["pruned_runs"].as_u64(), counts["runs_with_raw_spans"].as_u64()), (Some(2), Some(1)));
    let stored = std::process::Command::new("python3").args(["-c", "import sqlite3,sys; d=sqlite3.connect(sys.argv[1]); print(d.execute(\"SELECT count(*), group_concat(DISTINCT screen), max(p95_ms) FROM span_rollup\").fetchone())", db.to_str().unwrap()]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&stored.stdout).trim(), "(3, 'home', 12.0)");
}

#[test]
fn given_the_serve_mode_when_an_app_posts_a_screen_span_then_it_lands_in_the_database_with_its_attributes_and_the_receiver_allows_a_browser_origin() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("session.sqlite");
    let server = spawn_wf(&["test", "run", "--performance", "--serve", "--port", "0", "--db", db.to_str().unwrap()], &RunOpts::default().cwd(tmp.path()));
    wait_until(std::time::Duration::from_secs(20), "the receiver to announce its endpoint", || server.out().contains("\"endpoint\""));
    let announced: Value = serde_json::from_str(server.out().lines().find(|l| l.contains("\"endpoint\"")).unwrap()).unwrap();
    let endpoint = announced["endpoint"].as_str().unwrap().to_string();

    let posted = std::process::Command::new("python3").args(["-c", r#"
import json,sys,urllib.request
span = dict(traceId="a"*32, spanId="b"*16, name="ui.lcp", startTimeUnixNano="1", endTimeUnixNano="900000001", kind=1, attributes=[dict(key="screen", value=dict(stringValue="leetcode/[id]/problem"))])
body = {"resourceSpans":[{"resource":{"attributes":[dict(key="service.name", value=dict(stringValue="mla-tamagui")), dict(key="platform", value=dict(stringValue="web"))]},"scopeSpans":[{"spans":[span]}]}]}
req = urllib.request.Request(sys.argv[1]+"/v1/traces", json.dumps(body).encode(), {"Content-Type":"application/json"})
reply = urllib.request.urlopen(req)
pre = urllib.request.urlopen(urllib.request.Request(sys.argv[1]+"/v1/traces", method="OPTIONS"))
print(reply.status, reply.headers.get("Access-Control-Allow-Origin"), pre.status)
"#, &endpoint]).output().unwrap();
    server.signal("INT");
    assert_eq!(String::from_utf8_lossy(&posted.stdout).trim(), "200 * 204", "{}", String::from_utf8_lossy(&posted.stderr));

    let stored = std::process::Command::new("python3").args(["-c", "import sqlite3,sys; d=sqlite3.connect(sys.argv[1]); print(d.execute(\"SELECT s.name, a.attributes, r.suite, src.service FROM spans s JOIN span_attributes a USING(run_id,trace_id,span_id) JOIN runs r ON r.id=s.run_id JOIN span_sources src USING(run_id,trace_id,span_id)\").fetchone())", db.to_str().unwrap()]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&stored.stdout).trim(), r#"('ui.lcp', '{"platform": "web", "screen": "leetcode/[id]/problem"}', 'app-session', 'mla-tamagui')"#);
}

fn screen_sessions(db: &std::path::Path, sessions: &[(&str, &str, f64, f64)]) {
    let rows = serde_json::to_string(sessions).unwrap();
    let script = r#"
import json,sqlite3,sys
db = sqlite3.connect(sys.argv[1])
db.executescript("CREATE TABLE IF NOT EXISTS runs (id TEXT PRIMARY KEY, revision TEXT, profile TEXT, suite TEXT, started TEXT DEFAULT CURRENT_TIMESTAMP, passed INTEGER);"
                 "CREATE TABLE IF NOT EXISTS span_rollup (run_id TEXT, name TEXT, screen TEXT, calls INTEGER, p50_ms REAL, p95_ms REAL, max_ms REAL, PRIMARY KEY(run_id, name, screen));")
for run, started, p50, p95 in json.loads(sys.argv[2]):
    db.execute("INSERT INTO runs VALUES (?, 'sha', 'mac', 'app-session', ?, 1)", (run, started))
    db.execute("INSERT INTO span_rollup VALUES (?, 'ui.lcp', 'leetcode/library', 5, ?, ?, ?)", (run, p50, p95, p95))
    db.execute("INSERT INTO span_rollup VALUES (?, 'ui.lcp', 'leetcode/_layout', 5, 9000, 9000, 9000)", (run,))
db.commit()
"#;
    let out = std::process::Command::new("python3").args(["-c", script, db.to_str().unwrap(), &rows]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

fn check_screens(db: &std::path::Path, root: &std::path::Path) -> (i32, Value) {
    let result = run_wf(&["test", "run", "--performance", "--check-screens", "--db", db.to_str().unwrap()], &RunOpts::default().cwd(root));
    let json = result.stdout.lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok()).unwrap_or(Value::Null);
    (result.exit_code, json)
}

#[test]
fn given_app_sessions_when_the_screens_are_checked_then_a_budget_breach_or_a_regression_fails_and_a_steady_session_passes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let scenarios = root.join("clis/app-bench/scenarios");
    std::fs::create_dir_all(&scenarios).unwrap();
    std::fs::write(scenarios.join("app-screens.json"), r#"{"suite":"app-session","p95_ms":{"ui.fcp":250,"ui.lcp":1000},"regress_pct":50,"regress_min_ms":25,"screens":{}}"#).unwrap();

    // a steady session passes, and a layout root over every budget is not a screen
    let db = root.join("steady.sqlite");
    screen_sessions(&db, &[("r1", "2026-12-01 10:00:00", 100.0, 150.0), ("r2", "2026-12-02 10:00:00", 110.0, 160.0)]);
    let (code, steady) = check_screens(&db, root);
    assert_eq!((code, steady["ok"].clone(), steady["checked"].clone(), steady["run"].clone()), (0, Value::Bool(true), Value::from(1), Value::from("r2")), "{steady}");

    // a screen over its p95 budget fails
    let over = root.join("over.sqlite");
    screen_sessions(&over, &[("r1", "2026-12-01 10:00:00", 100.0, 150.0), ("r2", "2026-12-02 10:00:00", 1000.0, 1200.0)]);
    let (code, breach) = check_screens(&over, root);
    assert_eq!(code, 1);
    assert!(breach["violations"].as_array().unwrap().iter().any(|v| v["kind"] == "over-budget" && v["screen"] == "leetcode/library" && v["budget_ms"] == 1000), "{breach}");

    // a screen well within budget that got much slower than the session before fails as a regression
    let slower = root.join("slower.sqlite");
    screen_sessions(&slower, &[("r1", "2026-12-01 10:00:00", 100.0, 150.0), ("r2", "2026-12-02 10:00:00", 200.0, 250.0)]);
    let (code, regressed) = check_screens(&slower, root);
    assert_eq!(code, 1);
    assert_eq!(regressed["violations"][0]["kind"], "regressed", "{regressed}");

    // the same session passes on a machine whose profile has a wider budget
    std::fs::write(scenarios.join("app-screens.json"), r#"{"suite":"app-session","p95_ms":{"ui.lcp":1000},"profiles":{"mac":{"ui.lcp":2000}},"regress_pct":50,"regress_min_ms":25}"#).unwrap();
    let wide = root.join("wide.sqlite");
    screen_sessions(&wide, &[("r1", "2026-12-01 10:00:00", 1000.0, 1200.0)]);
    let (code, allowed) = check_screens(&wide, root);
    assert_eq!((code, allowed["profile"].clone()), (0, Value::from("mac")), "{allowed}");

    // a database with no session timings yet passes and says so
    let (code, empty) = check_screens(&root.join("none.sqlite"), root);
    assert_eq!((code, empty["checked"].clone()), (0, Value::from(0)), "{empty}");
}

#[test]
fn given_a_sealed_and_a_plain_database_when_opened_then_the_sealed_one_becomes_plain_in_place_and_the_plain_one_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let plain = b"SQLite format 3\0 rows rows".repeat(20);
    let sealed = tmp.path().join("sealed.sqlite");
    std::fs::write(&sealed, ci_database::seal_filter::clean(&[7; 32], &plain).unwrap()).unwrap();
    let untouched = tmp.path().join("plain.sqlite");
    std::fs::write(&untouched, &plain).unwrap();
    let opts = RunOpts::default().env("CI_DB_KEY", &"07".repeat(32));

    let opened = run_wf(&["perf", "seal", "open", sealed.to_str().unwrap()], &opts);
    let left = run_wf(&["perf", "seal", "open", untouched.to_str().unwrap()], &opts);

    assert_eq!((opened.exit_code, std::fs::read(&sealed).unwrap()), (0, plain.clone()), "{}", opened.stdout);
    assert_eq!(serde_json::from_str::<Value>(opened.stdout.lines().last().unwrap()).unwrap()["opened"], true);
    assert_eq!((left.exit_code, std::fs::read(&untouched).unwrap()), (0, plain));
    assert_eq!(serde_json::from_str::<Value>(left.stdout.lines().last().unwrap()).unwrap()["opened"], false);
}
