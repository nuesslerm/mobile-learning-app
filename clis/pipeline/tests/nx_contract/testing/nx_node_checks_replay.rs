use crate::nx_cache::{last_line, package_plan, ran, Workspace, HARNESS};
use serde_json::json;
use std::collections::BTreeSet;

#[test]
fn a_package_stage_replays_what_its_inputs_prove_and_refuses_to_run_past_the_cache() {
    let w = Workspace::copy();
    let packages = package_plan(&w);
    let expected: BTreeSet<String> = HARNESS.iter().flat_map(|n| ["typecheck", "lint", "test:unit"].map(|s| format!("{n} {s}"))).collect();
    let stage = |extra: &[&str]| {
        let _ = std::fs::remove_file(&w.log);
        let mut args = vec!["test", "run", "--lane", "node-checks", "--plan", packages.to_str().unwrap()];
        args.extend_from_slice(extra);
        let r = w.wf(&args, &[]);
        let did: BTreeSet<String> = std::fs::read_to_string(&w.log).unwrap_or_default().lines().map(str::to_string).collect();
        (r, did)
    };

    // Given every task of the stage passed once, and a second run with nothing changed replays them all
    let (r, did) = stage(&[]);
    assert_eq!((r.exit_code, did), (0, expected), "{}", r.stderr);
    assert_eq!(stage(&[]).1, ran(&[]));

    // When the stage is asked to run with --fresh, Then it refuses and no task runs
    let (r, did) = stage(&["--fresh"]);
    assert_eq!((r.exit_code, did), (2, ran(&[])), "{}\n{}", r.stdout, r.stderr);
    assert_eq!(last_line(&r)["ok"], json!(false), "{}", r.stdout);
}
