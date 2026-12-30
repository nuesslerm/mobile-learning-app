//! What the cache layers report: a structured event per operation on stderr and gauges to a metrics source, entered through the
//! `wf-bucket` binary's argv. The bucket is a loopback fake behind a PAR URL, the metrics source a loopback double of Better Stack's
//! OTLP ingest, the compiler cache a stub.
use crate::support::otlp::{gauges, Gauge};
use crate::support::{create_stub, run_wf, MockReply, MockServer, RunOpts, RunResult};
use std::time::{Duration, Instant};

const TOKEN: &str = "PAR-TOKEN-SECRET";

/// A bucket whose every answer is `status`.
fn bucket(status: u16) -> (MockServer, String) {
    let server = MockServer::start(None);
    server.queue(vec![MockReply::text(status, "")], true);
    let url = format!("http://127.0.0.1:{}/p/{TOKEN}/n/ns/b/build-cache/o/", server.port);
    (server, url)
}

/// The run's environment: both links, and the metrics double as the source gauges go to.
fn opts(bucket_url: &str, source: &MockServer) -> RunOpts {
    RunOpts::default().env("WF_CACHE_DEFAULT", "blob").env("BUILD_CACHE_READ_PAR_URL", bucket_url).env("BUILD_CACHE_WRITE_PAR_URL", bucket_url).env("WF_CI_METRICS_BASE", &format!("http://127.0.0.1:{}", source.port))
}

/// A compiler cache that starts, stops and counts nothing, first on PATH.
fn compiler_cache(dir: &std::path::Path) -> std::path::PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    create_stub(&bin.join("sccache"), r#"case "$1" in
  --version) echo "sccache 0.10.0" ;;
  --stop-server) printf 'Cache hits  0\nCache misses  0\nCache write errors  0\n' ;;
esac"#);
    bin
}

fn event(r: &RunResult, name: &str) -> Option<String> {
    r.stderr.lines().find(|l| l.contains("source=ci-cache") && l.contains(&format!("msg=\"{name}\""))).map(str::to_string)
}

fn has(seen: &[Gauge], metric: &str, scope: &str, name: &str) -> Option<f64> {
    seen.iter().find(|g| g.metric == metric && g.scope == scope && g.name == name).map(|g| g.value)
}

#[test]
fn a_run_on_a_dirty_tree_says_loudly_which_paths_made_it_read_only() {
    // Given a git repository with an untracked file, a bucket that has nothing, and a metrics source
    let (_bucket, url) = bucket(404);
    let source = MockServer::start(None);
    let repo = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(repo.path()).status().unwrap().success());
    git(&["init", "-q"]);
    std::fs::write(repo.path().join("scratch.txt"), "x").unwrap();

    let bin = tempfile::tempdir().unwrap();

    // When a command runs under the compiler cache there
    let r = run_wf(&["cache", "compiler", "--", "true"], &opts(&url, &source).cwd(repo.path()).bin_dir(&compiler_cache(bin.path())));

    // Then the run reads only, and a warn event names the reason and the dirty path
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(r.stderr.contains("wf: build cache reads only for this run"), "{r:?}");
    let line = event(&r, "cache.write.refused").unwrap_or_else(|| panic!("no refusal event: {r:?}"));
    assert!(line.contains("level=warn") && line.contains("reason=dirty") && line.contains("scratch.txt") && line.contains("changed=1"), "{line}");

    // And the compiler cache leaves one event and its gauges: requests by result, and how long it ran
    let events: Vec<_> = r.stderr.lines().filter_map(wf_bucket::cache_runs::session_from_line).filter(|event| event["kind"] == "compiler").collect();
    assert_eq!(events.len(), 1, "{r:?}");
    let seen = gauges(&source.requests());
    assert!(has(&seen, "ci.cache.requests", "compiler", "hit").is_some() && has(&seen, "ci.cache.step_seconds", "compiler", "run").is_some(), "{seen:?}");
}

#[test]
fn a_metrics_source_that_hangs_or_is_gone_costs_the_run_its_budget_and_nothing_else() {
    // Given an empty bucket and a metrics source that takes twenty seconds to answer
    let (_bucket, url) = bucket(404);
    let slow = MockServer::start(None);
    slow.delay(Duration::from_secs(20));
    let dir = tempfile::tempdir().unwrap();
    let bin = compiler_cache(dir.path());
    let started = Instant::now();

    // When a command runs under the compiler cache
    let r = run_wf(&["cache", "compiler", "--", "true"], &opts(&url, &slow).bin_dir(&bin));

    // Then it still succeeds, says the gauges were not sent, and did not wait for the source's answer
    assert_eq!(r.exit_code, 0, "{r:?}");
    let dropped = event(&r, "ci.metrics.timeout").or_else(|| event(&r, "ci.metrics.refused")).unwrap_or_else(|| panic!("no drop event: {r:?}"));
    assert!(dropped.contains("level=warn"), "{dropped}");
    assert!(started.elapsed() < Duration::from_secs(20), "waited {:?} on the metrics source", started.elapsed());

    // And a source that is not listening at all changes nothing about the command's result
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let gone = run_wf(&["cache", "compiler", "--", "true"], &opts(&url, &slow).env("WF_CI_METRICS_BASE", &format!("http://127.0.0.1:{closed}")).bin_dir(&bin));
    assert_eq!(gone.exit_code, 0, "{gone:?}");
}

#[test]
fn a_metrics_source_that_answers_in_a_few_seconds_still_receives_every_reading() {
    // Given an empty bucket and a metrics source that takes three seconds to answer, as a cold runner's first TLS request does
    let (_bucket, url) = bucket(404);
    let slow = MockServer::start(None);
    slow.delay(Duration::from_secs(3));
    let dir = tempfile::tempdir().unwrap();
    let bin = compiler_cache(dir.path());

    // When a command runs under the compiler cache and its readings are flushed at the end
    let r = run_wf(&["cache", "compiler", "--", "true"], &opts(&url, &slow).bin_dir(&bin));

    // Then nothing is reported dropped, and the source received the step's seconds
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(event(&r, "ci.metrics.timeout").is_none(), "{r:?}");
    let seen = gauges(&slow.requests());
    assert!(has(&seen, "ci.cache.step_seconds", "compiler", "run").is_some(), "{seen:?}");
}

#[test]
fn a_run_with_the_shared_cache_switched_off_says_so_in_a_line_and_a_warn_event() {
    // Given an environment that switches the shared build cache off
    let (bucket, url) = bucket(200);
    let source = MockServer::start(None);
    let dir = tempfile::tempdir().unwrap();
    let bin = compiler_cache(dir.path());

    // When a command runs under the compiler cache
    let r = run_wf(&["cache", "compiler", "--", "true"], &opts(&url, &source).env("WF_BLOB_CACHE", "off").bin_dir(&bin));

    // Then the run is cold, not red, one stderr line says the cache is disabled and why, and a warn event carries the reason
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(r.stderr.contains("wf: build cache disabled for this run, WF_BLOB_CACHE=off"), "{}", r.stderr);
    let line = event(&r, "cache.shim.disabled").unwrap_or_else(|| panic!("no cache.shim.disabled event: {r:?}"));
    assert!(line.contains("level=warn") && line.contains("reason=WF_BLOB_CACHE=off"), "{line}");

    // And the store was never asked
    assert!(bucket.requests().is_empty());
}

fn metric_rows(db: &std::path::Path) -> Vec<(String, String, String)> {
    let mut rows: Vec<(String, String, String)> = wf_bucket::ci_db::metrics_of_run(db, "4242").unwrap().into_iter().map(|m| (m.metric, m.scope, m.name)).collect();
    rows.sort_by(|a, b| (&a.0, &a.2).cmp(&(&b.0, &b.2)));
    rows
}

#[test]
fn a_job_whose_metrics_source_is_down_still_leaves_every_reading_as_a_row_of_ci_metric() {
    // Given an empty bucket, a job-local database, and a metrics source that is not listening
    let (_bucket, url) = bucket(404);
    let dir = tempfile::tempdir().unwrap();
    let bin = compiler_cache(dir.path());
    let db = dir.path().join("rows.sqlite");
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let opts = opts(&url, &MockServer::start(None))
        .env("WF_CI_METRICS_BASE", &format!("http://127.0.0.1:{closed}"))
        .env("WF_CI_DB", &db.display().to_string())
        .env("GITHUB_RUN_ID", "4242")
        .bin_dir(&bin);

    // When a command runs under the compiler cache
    let r = run_wf(&["cache", "compiler", "--", "true"], &opts);

    // Then the run is not red, and the database holds the step's seconds the source never received
    assert_eq!(r.exit_code, 0, "{r:?}");
    let rows = metric_rows(&db);
    assert!(rows.iter().any(|(m, s, n)| (m.as_str(), s.as_str(), n.as_str()) == ("ci.cache.step_seconds", "compiler", "run")), "{rows:?}");
}

#[test]
fn a_job_with_no_local_database_and_a_working_source_writes_no_rows_and_still_sends() {
    // Given an empty bucket, a working metrics source and no database
    let (_bucket, url) = bucket(404);
    let source = MockServer::start(None);
    let dir = tempfile::tempdir().unwrap();
    let bin = compiler_cache(dir.path());

    // When a command runs under the compiler cache with the database switched off
    let r = run_wf(&["cache", "compiler", "--", "true"], &opts(&url, &source).env("WF_CI_DB", "off").bin_dir(&bin));

    // Then the source got the gauges and nothing complained about a missing database
    assert_eq!(r.exit_code, 0, "{r:?}");
    assert!(has(&gauges(&source.requests()), "ci.cache.step_seconds", "compiler", "run").is_some());
    assert!(event(&r, "ci.metrics.not_kept").is_none(), "{r:?}");
}

#[test]
fn a_gauge_the_catalogue_does_not_name_is_refused_and_a_catalogued_one_is_kept() {
    // Given a batch of one catalogued name and one that was never documented
    let mut batch = wf_bucket::ci_metrics::Gauges::new();

    // When both are set
    batch.set("ci.run.wall_s", "4242", "all", 1900.0).set("ci.run.wal_s", "4242", "all", 1.0);

    // Then only the catalogued reading is held, and the refused name is told
    assert_eq!(batch.readings().iter().map(|r| r.metric.as_str()).collect::<Vec<_>>(), ["ci.run.wall_s"]);
    assert_eq!(batch.rejected(), ["ci.run.wal_s"]);
}

#[test]
fn every_gauge_name_the_ci_crates_send_is_in_the_catalogue_and_every_catalogue_entry_is_sent_by_someone() {
    // Given the sources of the crates that build gauges, and the names that are events or file names, not gauges
    let not_gauges = ["ci.metrics.not_kept", "ci.metrics.refused", "ci.metrics.timeout", "ci.metrics.unknown", "ci.job.failed", "ci.sealed", "ci.sqlite"];
    let mut found = std::collections::BTreeSet::new();
    let mut stack = vec![wf_testkit::repo_root().join("clis")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if !matches!(name.as_str(), "target" | "tests" | "node_modules" | ".git" | "telemetry") {
                    stack.push(path);
                }
            } else if name.ends_with(".rs") && !name.ends_with("ci_metric_catalog.rs") {
                for literal in std::fs::read_to_string(&path).unwrap_or_default().split('"').skip(1).step_by(2) {
                    let parts: Vec<&str> = literal.split('.').collect();
                    let word = |p: &&str| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
                    if parts.len() == 3 && parts[0] == "ci" && parts.iter().all(word) && !not_gauges.contains(&literal) {
                        found.insert(literal.to_string());
                    }
                }
            }
        }
    }

    // When they are compared with the catalogue
    let catalogued: std::collections::BTreeSet<String> = wf_bucket::ci_metric_catalog::CATALOG.iter().map(|m| m.name.to_string()).collect();

    // Then no name is sent that the catalogue lacks, and none is catalogued that nothing sends
    assert_eq!(found.difference(&catalogued).collect::<Vec<_>>(), Vec::<&String>::new(), "sent but not catalogued");
    assert_eq!(catalogued.difference(&found).collect::<Vec<_>>(), Vec::<&String>::new(), "catalogued but never sent");
}
