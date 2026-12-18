//! `wf ci db` through the built binary: two jobs' local databases are merged into one file, a row both hold is kept once, and the queries
//! read what was merged. The shared file on the state ref is read and written through a bare repository standing in for GitHub.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::json;

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";

fn opts(db: &std::path::Path) -> RunOpts {
    RunOpts::default().env("CI_DB_KEY", KEY).env("WF_CI_DB", &db.display().to_string())
}

#[test]
fn given_two_jobs_rows_when_merged_into_one_database_then_each_row_is_kept_once_and_the_queries_read_them() {
    // Given two jobs that each recorded rows into their own local database, one row in both
    let dir = tempfile::tempdir().unwrap();
    let (a, b, sealed) = (dir.path().join("a.sqlite"), dir.path().join("b.sqlite"), dir.path().join("ci.sealed"));
    for (db, table, row) in [(&a, "TEST_RESULTS", r#"{"suite":"flow","ok":true}"#), (&a, "TEST_RESULTS", r#"{"suite":"flow","ok":true}"#), (&b, "TEST_RESULTS", r#"{"suite":"flow","ok":true}"#), (&b, "WF_USAGE", r#"{"command":"test run","exit_code":0}"#)] {
        let r = run_wf(&["ci", "db", "record", table, row], &opts(db));
        assert_eq!((r.exit_code, last_json(&r)["recorded"].clone()), (0, json!(true)), "{}{}", r.stdout, r.stderr);
    }
    // When both are merged into one file
    let sealed_arg = sealed.display().to_string();
    let merged = run_wf(&["ci", "db", "merge", "--db-file", &sealed_arg, &a.display().to_string(), &b.display().to_string()], &opts(&a));
    // Then two distinct rows went in, 
    assert_eq!((merged.exit_code, last_json(&merged)["merged"].clone()), (0, json!(2)), "{}{}", merged.stdout, merged.stderr);
    // And a query reads each table's row once, by its JSON fields
    let q = run_wf(&["ci", "db", "query", "--db-file", &sealed_arg, "SELECT (SELECT COUNT(*) FROM TEST_RESULTS) AS runs, (SELECT COMMAND FROM WF_USAGE) AS cmd"], &opts(&a));
    assert_eq!(last_json(&q)["rows"], json!([{"runs": 1, "cmd": "test run"}]), "{}{}", q.stdout, q.stderr);
    // And merging the same file again adds nothing
    let again = run_wf(&["ci", "db", "merge", "--db-file", &sealed_arg, &b.display().to_string()], &opts(&a));
    assert_eq!(last_json(&again)["merged"], json!(0));
    // And an unknown table is refused before anything is written
    let refused = run_wf(&["ci", "db", "record", "USERS", "{}"], &opts(&a));
    assert!(last_json(&refused)["error"].as_str().unwrap().contains("is not one of"), "{}", refused.stdout);
}

#[test]
fn given_no_local_database_when_a_row_is_recorded_then_nothing_is_written_and_the_command_still_succeeds() {
    // Given a run outside a hosted job (the kit sets WF_CI_DB=off)
    // When a row is recorded
    let r = run_wf(&["ci", "db", "record", "TEST_RESULTS", r#"{"suite":"flow"}"#], &RunOpts::default());
    // Then nothing was kept and the command did not fail
    assert_eq!((r.exit_code, last_json(&r)["recorded"].clone()), (0, json!(false)), "{}{}", r.stdout, r.stderr);
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git").args(args).current_dir(dir).output().expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn job(root: &std::path::Path, name: &str) -> std::path::PathBuf {
    let dir = root.join(name);
    std::fs::create_dir(&dir).unwrap();
    git(&dir, &["init", "--quiet"]);
    git(&dir, &["remote", "add", "origin", root.join("origin.git").to_str().unwrap()]);
    dir
}

#[test]
fn given_two_runs_when_each_merges_into_the_shared_database_then_the_next_reader_sees_both() {
    // Given a bare repository standing in for GitHub and three clones, as three runners
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "--bare", "--quiet", "origin.git"]);
    let (first, second, reader) = (job(root.path(), "first"), job(root.path(), "second"), job(root.path(), "reader"));
    let slow = std::time::Duration::from_secs(120);
    let record = |dir: &std::path::Path, name: &str| {
        let db = dir.join("rows.sqlite");
        let r = run_wf(&["ci", "db", "record", "TEST_RESULTS", &format!(r#"{{"suite":"{name}","ok":true}}"#)], &opts(&db).cwd(dir));
        assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
        db
    };
    // When each run merges its rows without --db-file
    for (dir, name) in [(&first, "alpha"), (&second, "beta")] {
        let db = record(dir, name);
        let merged = run_wf(&["ci", "db", "merge", &db.display().to_string()], &opts(&db).cwd(dir).timeout(slow));
        assert_eq!((merged.exit_code, last_json(&merged)["merged"].clone()), (0, json!(1)), "{}{}", merged.stdout, merged.stderr);
    }
    // Then a fresh clone reads both runs' rows from the state ref, and the file there is sealed
    let q = run_wf(&["ci", "db", "query", "SELECT COUNT(*) AS n FROM TEST_RESULTS"], &RunOpts::default().env("CI_DB_KEY", KEY).cwd(&reader).timeout(slow));
    assert_eq!(last_json(&q)["rows"], json!([{"n": 2}]), "{}{}", q.stdout, q.stderr);
}
