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
    let mut server = spawn_wf(&["test", "run", "--performance", "--serve", "--port", "0", "--db", db.to_str().unwrap()], &RunOpts::default().cwd(tmp.path()));
    wait_until(std::time::Duration::from_secs(20), "the receiver to announce its endpoint", || server.out().contains("\"endpoint\""));
    let announced: Value = serde_json::from_str(server.out().lines().find(|l| l.contains("\"endpoint\"")).unwrap()).unwrap();
    let endpoint = announced["endpoint"].as_str().unwrap().to_string();

    let posted = std::process::Command::new("python3").args(["-c", r#"
import json,sys,urllib.request
span = dict(traceId="a"*32, spanId="b"*16, name="ui.lcp", startTimeUnixNano="1", endTimeUnixNano="900000001", kind=1, attributes=[dict(key="screen", value=dict(stringValue="leetcode/[id]/problem"))])
body = {"resourceSpans":[{"resource":{"attributes":[dict(key="service.name", value=dict(stringValue="mla-tamagui"))]},"scopeSpans":[{"spans":[span]}]}]}
req = urllib.request.Request(sys.argv[1]+"/v1/traces", json.dumps(body).encode(), {"Content-Type":"application/json"})
reply = urllib.request.urlopen(req)
pre = urllib.request.urlopen(urllib.request.Request(sys.argv[1]+"/v1/traces", method="OPTIONS"))
print(reply.status, reply.headers.get("Access-Control-Allow-Origin"), pre.status)
"#, &endpoint]).output().unwrap();
    server.signal("INT");
    assert_eq!(String::from_utf8_lossy(&posted.stdout).trim(), "200 * 204", "{}", String::from_utf8_lossy(&posted.stderr));

    let stored = std::process::Command::new("python3").args(["-c", "import sqlite3,sys; d=sqlite3.connect(sys.argv[1]); print(d.execute(\"SELECT s.name, a.attributes, r.suite, src.service FROM spans s JOIN span_attributes a USING(run_id,trace_id,span_id) JOIN runs r ON r.id=s.run_id JOIN span_sources src USING(run_id,trace_id,span_id)\").fetchone())", db.to_str().unwrap()]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&stored.stdout).trim(), r#"('ui.lcp', '{"screen": "leetcode/[id]/problem"}', 'app-session', 'mla-tamagui')"#);
}
