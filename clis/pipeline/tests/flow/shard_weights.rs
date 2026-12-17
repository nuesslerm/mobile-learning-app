//! `wf ci plan shard-weights` through the built binary, against a sealed CI database made the way the report job makes it (job-local files merged by `wf ci db
//! merge`): `--pin` writes the weights the database measures (the shard runner's unit spans `CI_UNIT`, else the Nx tasks `CI_TASK`) and fails for a stage it has no measurement for, `--report` sets one run's
//! split against what it measured.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::{json, Value};

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";

fn opts() -> RunOpts {
    // GITHUB_RUN_ID is the run `--report` reports when no `--run` is given: on a hosted runner it names the run itself, which the sealed file does not hold
    RunOpts::default().env("CI_DB_KEY", KEY).env("WF_CI_DB", "off").env("GITHUB_RUN_ID", "")
}

/// A job-local database with the rows a job leaves, merged into a sealed file the verbs read with `--db-file`.
fn sealed(dir: &std::path::Path, statements: &str) -> String {
    let local = dir.join("rows.sqlite");
    let conn = wf_bucket::ci_db::open_ledger(&local).unwrap();
    conn.execute_batch(statements).unwrap();
    drop(conn);
    let sealed = dir.join("ci.sealed").display().to_string();
    let r = run_wf(&["ci", "db", "merge", "--db-file", &sealed, &local.display().to_string()], &opts());
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    sealed
}

/// One measured unit for every stage a test does not look at, because a pin without a measurement for a stage is an error.
fn others(except: &[&str]) -> String {
    let both = ["flow-tests", "typecheck-lint-unit-tests"];
    ["flow-tests", "typecheck-lint-unit-tests", "integration-tests", "cli-e2e-tests", "browser-e2e-tests", "android-e2e-tests"]
        .iter()
        .flat_map(|s| {
            let skipped = except.contains(s);
            // a stage a test measures rust units of still needs its node lane measured
            let mut rows = vec![unit("1", s, "filler", 10_000)];
            if !skipped && both.contains(s) {
                rows.push(unit("1", s, "crate-filler", 10_000));
            }
            if skipped && !both.contains(s) {
                rows.clear();
            }
            rows
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fixture() -> String {
    wf_testkit::repo_root().join("clis/pipeline/data/shard-weights.fixture.json").display().to_string()
}

fn unit(run: &str, stage: &str, name: &str, ms: i64) -> String {
    format!("INSERT INTO CI_UNIT VALUES ('{run}','{stage}','{stage}','{name}',1,2,{ms},'ran');")
}

fn task(run: &str, job: &str, task: &str, ms: i64) -> String {
    format!("INSERT INTO CI_TASK (RUN_ID, SHA, TS, JOB, TASK, HASH, OUTCOME, MS, PASSED) VALUES ('{run}','a',1,'{job}','{task}','h{ms}','ran',{ms},1);")
}

#[test]
fn the_weights_file_is_regenerated_from_unit_spans_with_nx_tasks_for_units_that_have_none_and_android_units_included() {
    // Given spans of two flow units (one also seen by Nx with a different time), an Nx-only flow unit and an Android test seen only by Nx
    let dir = tempfile::tempdir().unwrap();
    let seeded = dir.path().join("weights.json");
    let statements = [
        unit("1", "flow-tests", "crate-a", 120_000),
        unit("2", "flow-tests", "crate-a", 180_000),
        unit("3", "flow-tests", "crate-a", 600_000),
        task("1", "flow-tests (1/2)", "crate-a:cargo-flow", 9_000),
        task("1", "flow-tests (2/2)", "crate-b:cargo-flow", 61_500),
        task("1", "android-e2e-tests (1/2)", "e2e-voice-edit:e2e-android", 170_000),
        task("1", "android-e2e-tests (2/2)", "e2e-local-run:e2e-android", 36_200),
        others(&["flow-tests", "android-e2e-tests"]),
    ]
    .join("\n");
    let sealed = sealed(dir.path(), &statements);

    // When the weights are regenerated and written
    let r = run_wf(&["ci", "plan", "shard-weights", "--pin", &seeded.display().to_string(), "--db-file", &sealed], &opts());

    // Then a unit with spans takes their median (180 s), not the Nx task's 9 s; an Nx-only unit takes its tasks; the Android tests are weighted too; the rest stays
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&seeded).unwrap()).unwrap();
    let flow = &file["lanes"]["rust-flow"]["units"];
    assert_eq!((flow["crate-a"].clone(), flow["crate-b"].clone(), flow["crate-old"].clone()), (json!(180), json!(62), json!(null)), "{file}");
    assert_eq!((file["lanes"]["android"]["units"]["voice-edit"].clone(), file["lanes"]["android"]["units"]["local-run"].clone()), (json!(170), json!(37)), "{file}");
    let keys: Vec<&str> = flow.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(&keys[..2], ["crate-a", "crate-b"], "longest first");
}

#[test]
fn a_pin_of_a_database_that_holds_no_measurement_for_a_stage_fails_and_names_the_stage() {
    // Given a sealed database that measured only the flow stage
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("weights.json");
    let sealed = sealed(dir.path(), &unit("1", "flow-tests", "crate-a", 120_000));

    // When the weights are pinned
    let r = run_wf(&["ci", "plan", "shard-weights", "--pin", &out.display().to_string(), "--db-file", &sealed], &opts());

    // Then it fails naming a stage without a measurement, and writes no file to deal from
    assert_eq!(r.exit_code, 1, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains("holds no measured unit of"), "{}", r.stdout);
    assert!(!out.exists());
}

#[test]
fn a_database_that_has_no_unit_spans_yet_still_pins_from_nx_tasks() {
    // Given a sealed database with only Nx task rows
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("weights.json");
    let sealed = sealed(dir.path(), &[task("1", "flow-tests (1/2)", "crate-b:cargo-flow", 61_500), others(&["flow-tests"])].join("\n"));

    // When the weights are regenerated
    let r = run_wf(&["ci", "plan", "shard-weights", "--pin", &out.display().to_string(), "--db-file", &sealed], &opts());

    // Then the unit is weighted from its task
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(file["lanes"]["rust-flow"]["units"]["crate-b"], json!(62), "{file}");
}

#[test]
fn a_flow_or_contract_group_s_nx_task_is_weighted_as_the_unit_crate_slash_group_and_the_rest_stays_the_crate() {
    // Given a sealed database whose Nx tasks ran a crate's rest of the flow suite and two of its groups
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("weights.json");
    let statements = [task("1", "flow-tests (1/3)", "crate-big:cargo-flow", 37_000), task("1", "flow-tests (2/3)", "crate-big:cargo-contract-heavy", 185_000), task("1", "flow-tests (3/3)", "crate-big:cargo-flow-other", 176_000), others(&["flow-tests"])].join("\n");
    let sealed = sealed(dir.path(), &statements);

    // When the weights are regenerated
    let r = run_wf(&["ci", "plan", "shard-weights", "--pin", &out.display().to_string(), "--db-file", &sealed], &opts());

    // Then each group is a unit named `crate/group` and the rest is the crate, the keys the plan deals out
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let flow = &file["lanes"]["rust-flow"]["units"];
    assert_eq!((flow["crate-big"].clone(), flow["crate-big/heavy"].clone(), flow["crate-big/other"].clone()), (json!(37), json!(185), json!(176)), "{file}");
}

#[test]
fn the_committed_weights_split_the_pipeline_crate_s_flow_suite_into_two_groups_and_the_rest() {
    // Given the committed weights file
    let committed: Value = serde_json::from_str(&std::fs::read_to_string(wf_testkit::repo_root().join("clis/pipeline/data/shard-weights.fixture.json")).unwrap()).unwrap();
    let units = &committed["lanes"]["rust-flow"]["units"];

    // When the units of crate-pipeline are read
    let seconds = |k: &str| units[k].as_u64().unwrap_or_else(|| panic!("no weight for {k}"));

    // Then both groups are weighted, and the rest is lighter than either, so the deal can spread them
    assert!(seconds("crate-pipeline/nx_cache") > seconds("crate-pipeline") && seconds("crate-pipeline/nx_crates") > seconds("crate-pipeline"), "{units}");
}

#[test]
fn a_report_sets_each_shards_predicted_seconds_from_the_committed_weights_against_the_seconds_its_units_took() {
    // Given a run of two flow shards whose two units took 20 s more and 30 s less than the committed weights say
    let committed: Value = serde_json::from_str(&std::fs::read_to_string(wf_testkit::repo_root().join("clis/pipeline/data/shard-weights.fixture.json")).unwrap()).unwrap();
    let weight = |u: &str| committed["lanes"]["rust-flow"]["units"][u].as_i64().unwrap();
    let (heavy, light) = ("crate-deploy", "crate-orca-serve");
    assert!(weight(heavy) > weight(light), "the test names the heavier unit first");
    let dir = tempfile::tempdir().unwrap();
    let statements = [
        unit("9", "flow-tests", heavy, (weight(heavy) + 20) * 1000),
        unit("9", "flow-tests", light, (weight(light) - 30) * 1000),
        "INSERT INTO CI_JOB (RUN_ID, SHA, TS, KIND, JOB, SECS, QUEUED) VALUES ('9','a',1,'flow-tests','flow-tests (1/2)',1,0), ('9','a',1,'flow-tests','flow-tests (2/2)',1,0);".to_string(),
    ]
    .join("\n");
    let sealed = sealed(dir.path(), &statements);

    // When the split of that run is reported
    let r = run_wf(&["ci", "plan", "shard-weights", "--report", "--run", "9", "--db-file", &sealed], &opts().env("WF_SHARD_WEIGHTS_FILE", &fixture()));

    // Then the heavy unit is alone on shard 1 and the light one on shard 2, each with its predicted and its actual seconds, and the table says how far off each was
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    let out = last_json(&r);
    assert_eq!(out["stages"], json!([{"stage": "flow-tests", "shards": 2, "predicted_s": [weight(heavy), weight(light)], "actual_s": [weight(heavy) + 20, weight(light) - 30]}]), "{out}");
    let table = out["table"].as_str().unwrap();
    assert!(table.contains("| flow-tests | 1/2 |") && table.contains("+20 s") && table.contains("-30 s"), "{table}");

    // And the newest run is the default
    let newest = run_wf(&["ci", "plan", "shard-weights", "--report", "--db-file", &sealed], &opts().env("WF_SHARD_WEIGHTS_FILE", &fixture()));
    assert_eq!(last_json(&newest)["run"], json!("9"));
}

#[test]
fn a_pinned_report_keeps_the_shard_order_and_shows_unmeasured_work() {
    // Given a pinned lane with replayed, fresh and missing observations, and a skipped lane
    let dir = tempfile::tempdir().unwrap();
    let plan = dir.path().join("plan.json");
    let weights = dir.path().join("shard-weights.json");
    std::fs::write(&plan, json!({"run": "9", "sha": "a", "shards": {
        "node-flow": {"scheduled": true, "units": [["quick", "missing"], ["heavy"], ["new"]]},
        "browser": {"scheduled": false, "units": [["unused"]]}
    }}).to_string()).unwrap();
    std::fs::write(&weights, json!({"schema": 2, "lanes": {"node-flow": {"default": 20, "units": {"quick": 9, "missing": 30, "heavy": 100}}}}).to_string()).unwrap();
    let statements = [unit("9", "node-flow", "quick", 9_000), unit("9", "flow-tests", "heavy", 0).replace("'ran'", "'hit'"), unit("9", "node-flow", "new", 3_500)];
    let db = sealed(dir.path(), &statements.join("\n"));

    // When the report reads the setup plan and its weights
    let report = run_wf(&["ci", "plan", "shard-weights", "--report", "--run", "9", "--plan", plan.to_str().unwrap(), "--db-file", &db], &opts().env("GITHUB_SHA", "a").env("WF_SHARD_WEIGHTS_FILE", weights.to_str().unwrap()));

    // Then the results stay in pinned order and distinguish skipped, replayed and unknown work
    assert_eq!(report.exit_code, 0, "{}{}", report.stdout, report.stderr);
    let out = last_json(&report);
    assert_eq!(out["lanes"], json!([{"lane": "node-flow", "shards": 3, "predicted_s": [39, 100, null], "actual_s": [null, 0, 4]}]));
    assert_eq!(out["shard_counts"], "pinned setup plan");
    assert!(out["table"].as_str().unwrap().contains("| node-flow | 3/3 | — | 4 s | — |"));

    let mismatch = run_wf(&["ci", "plan", "shard-weights", "--report", "--run", "8", "--plan", plan.to_str().unwrap(), "--db-file", &db], &opts().env("GITHUB_SHA", "a").env("WF_SHARD_WEIGHTS_FILE", weights.to_str().unwrap()));
    assert_eq!(mismatch.exit_code, 1);
    assert!(last_json(&mismatch)["error"].as_str().unwrap().contains("different run"));
}

#[test]
fn a_report_of_a_run_the_database_does_not_hold_says_what_to_do_and_exits_1() {
    // Given a sealed database with no unit spans
    let dir = tempfile::tempdir().unwrap();
    let sealed = sealed(dir.path(), &task("1", "flow-tests (1/2)", "crate-b:cargo-flow", 1_000));

    // When a report is asked for
    let r = run_wf(&["ci", "plan", "shard-weights", "--report", "--run", "5", "--db-file", &sealed], &opts());

    // Then it refuses with a next step
    let out = last_json(&r);
    assert_eq!((r.exit_code, out["ok"].clone()), (1, json!(false)), "{}", r.stdout);
    assert!(out["error"].as_str().unwrap().contains("no rows of run 5") && out["next"].is_string(), "{out}");
}

#[test]
fn a_lane_asked_for_its_count_sizes_its_shards_from_its_own_units_and_the_lane_alone() {
    // Given a plan holding a crate's flow unit and a package's flow unit, and the committed lane weights
    let dir = tempfile::tempdir().unwrap();
    let plan = dir.path().join("plan.json");
    let tests = [
        json!({"kind": "flow", "lane": "rust-flow", "nxTask": "crate-deploy:cargo-flow", "unit": "crate-deploy"}),
        json!({"kind": "flow", "lane": "node-flow", "nxTask": "mla-tamagui:test:flow", "unit": "mla-tamagui"}),
    ];
    let lanes = json!({"rust-flow": ["on:rust", "run:flow"], "node-flow": ["on:node", "run:flow"], "rust-checks": ["on:rust", "run:checks"]});
    std::fs::write(&plan, json!({"sha": "a", "lanes": lanes, "tests": tests}).to_string()).unwrap();

    // When each lane is counted against a 150 s shard
    let count = |lane: &str| {
        let r = run_wf(&["test", "run", "--lane", lane, "--count", "--plan", &plan.display().to_string(), "--target-s", "150"], &opts().env("WF_SHARD_WEIGHTS_FILE", &fixture()));
        last_json(&r)
    };
    let (rust, node, none) = (count("rust-flow"), count("node-flow"), count("rust-checks"));

    // Then rust-flow holds crate-deploy alone (260 s, one shard sized to it), node-flow holds the package, and a lane with no entry needs none
    assert_eq!((rust["lane"].clone(), rust["count"].clone(), node["count"].clone(), none["count"].clone()), (json!("rust-flow"), json!(1), json!(1), json!(0)), "{rust}{node}{none}");

    let missing_file = dir.path().join("missing-weights.json");
    let r = run_wf(&["test", "run", "--lane", "rust-flow", "--count", "--plan", plan.to_str().unwrap()], &opts().env("WF_SHARD_WEIGHTS_FILE", missing_file.to_str().unwrap()));
    assert_eq!(r.exit_code, 1);
    assert!(last_json(&r)["error"].as_str().unwrap().contains("no pinned shard weights"));
}
