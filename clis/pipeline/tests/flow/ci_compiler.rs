//! `wf ci compiler-output` through the built binary: the counts of a bundle come back as JSON, as one event line for the run comment
//! and as readings in the job's local CI database; a path without a bundle is refused with what to pass.
use crate::support::{last_json, run_wf, RunOpts};
use serde_json::json;

const KEY: &str = "0707070707070707070707070707070707070707070707070707070707070707";
// two stacks left to the runtime (one of each), three flattened elements, one of them bound to the theme
const BUNDLE: &str = r#"(0,o.jsxs)(r(d[2]).XStack,{testID:b,items:"center"});(0,l.jsx)(r(d[2]).YStack,{gap:"2"});
function t(){return t._??(t._={flexDirection:"column",flex:1})}t();function s(){return s._??(s._={flexDirection:"row"})}s();
function u(){return u._??(u._={padding:8})}u();var c=r(d[1]).View,n=r(d[2])._withStableStyle(c,(o,l)=>[t._??t()],!0);
"#;

#[test]
fn given_an_exported_bundle_when_its_compiler_output_is_counted_then_the_counts_are_printed_logged_and_kept_in_the_job_database() {
    // Given an export directory whose largest .js file is the bundle, beside a smaller script
    let dir = tempfile::tempdir().unwrap();
    let js = dir.path().join("export/_expo/static/js/ios");
    std::fs::create_dir_all(&js).unwrap();
    std::fs::write(js.join("index-abc.js"), BUNDLE).unwrap();
    std::fs::write(js.join("small.js"), "var a=r(d[0]).XStack,{}").unwrap();
    let (db, sealed) = (dir.path().join("rows.sqlite"), dir.path().join("ci.sealed"));
    let opts = RunOpts::default().env("CI_DB_KEY", KEY).env("WF_CI_DB", &db.display().to_string()).env("GITHUB_RUN_ID", "77");

    // When the directory is counted
    let r = run_wf(&["ci", "compiler-output", &dir.path().join("export").display().to_string(), "--skin", "tamagui"], &opts);

    // Then the JSON holds the counts of the bundle, not of the smaller file
    let out = last_json(&r);
    assert_eq!(r.exit_code, 0, "{}{}", r.stdout, r.stderr);
    assert_eq!(
        (out["ok"].clone(), out["runtimeXStack"].clone(), out["runtimeYStack"].clone(), out["hoistedStyles"].clone(), out["stableStyleViews"].clone(), out["bundleBytes"].clone()),
        (json!(true), json!(1), json!(1), json!(3), json!(1), json!(BUNDLE.len())),
        "{}",
        r.stdout
    );
    assert!(out["bundle"].as_str().unwrap().ends_with("index-abc.js"), "{}", r.stdout);
    // And the job's log carries the one line the run comment reads
    assert!(
        r.stderr.contains(r#"msg="compiler.output" skin=tamagui runtime_xstack=1 runtime_ystack=1 hoisted_styles=3 stable_style_views=1"#),
        "{}",
        r.stderr
    );
    // And the readings are in the job's database, one per measure, under the run
    let sealed_arg = sealed.display().to_string();
    let merged = run_wf(&["ci", "db", "merge", "--sealed-file", &sealed_arg, &db.display().to_string()], &opts);
    assert_eq!(merged.exit_code, 0, "{}{}", merged.stdout, merged.stderr);
    let q = run_wf(
        &["ci", "db", "query", "--sealed-file", &sealed_arg, "SELECT NAME, VALUE FROM CI_METRIC WHERE METRIC = 'ci.compiler.output' AND RUN_ID = '77' AND SCOPE = 'tamagui' ORDER BY NAME"],
        &opts,
    );
    assert_eq!(
        last_json(&q)["rows"],
        json!([
            {"name": "bundle_bytes", "value": BUNDLE.len() as f64},
            {"name": "hoisted_styles", "value": 3.0},
            {"name": "runtime_xstack", "value": 1.0},
            {"name": "runtime_ystack", "value": 1.0},
            {"name": "stable_style_views", "value": 1.0}
        ]),
        "{}{}",
        q.stdout,
        q.stderr
    );
}

#[test]
fn given_a_directory_without_a_bundle_when_it_is_counted_then_the_command_says_what_to_pass() {
    // Given an empty directory
    let dir = tempfile::tempdir().unwrap();

    // When it is counted
    let r = run_wf(&["ci", "compiler-output", &dir.path().display().to_string()], &RunOpts::default());

    // Then it is refused with the next step, and nothing is reported as a count
    let out = last_json(&r);
    assert_eq!((r.exit_code, out["ok"].clone()), (1, json!(false)), "{}{}", r.stdout, r.stderr);
    assert!(out["error"].as_str().unwrap().contains("no .js file") && out["next"].as_str().unwrap().contains("--no-bytecode"), "{}", r.stdout);
}

#[test]
fn given_a_bundle_with_a_source_map_when_its_compiler_output_is_counted_then_the_files_that_still_call_a_runtime_stack_are_listed() {
    // Given a bundle whose first line holds both stacks, and a map that places that line in one source file
    let dir = tempfile::tempdir().unwrap();
    let js = dir.path().join("export/_expo/static/js/ios");
    std::fs::create_dir_all(&js).unwrap();
    std::fs::write(js.join("index-abc.js"), BUNDLE).unwrap();
    std::fs::write(js.join("index-abc.js.map"), r#"{"version":3,"sources":["Screen.tsx"],"names":[],"mappings":"AAAA"}"#).unwrap();
    let opts = RunOpts::default().env("CI_DB_KEY", KEY).env("WF_CI_DB", &dir.path().join("rows.sqlite").display().to_string()).env("GITHUB_RUN_ID", "78");

    // When the directory is counted
    let r = run_wf(&["ci", "compiler-output", &dir.path().join("export").display().to_string()], &opts);

    // Then the file is named with its two runtime stacks
    let out = last_json(&r);
    assert_eq!(out["leftovers"], json!([{ "file": "Screen.tsx", "stacks": 2 }]), "{}", r.stdout);
    // And the same file is a gauge of the job's database, which the dashboard lists per build
    let sealed = dir.path().join("ci.sealed").display().to_string();
    let merged = run_wf(&["ci", "db", "merge", "--sealed-file", &sealed, &dir.path().join("rows.sqlite").display().to_string()], &opts);
    assert_eq!(merged.exit_code, 0, "{}{}", merged.stdout, merged.stderr);
    let q = run_wf(&["ci", "db", "query", "--sealed-file", &sealed, "SELECT NAME, VALUE FROM CI_METRIC WHERE METRIC = 'ci.compiler.output' AND NAME LIKE 'leftover:%'"], &opts);
    assert_eq!(last_json(&q)["rows"], json!([{ "name": "leftover:Screen.tsx", "value": 2.0 }]), "{}{}", q.stdout, q.stderr);
}
