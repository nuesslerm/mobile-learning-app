use crate::nx_cache::{last_line, set, write_script, Workspace};
use serde_json::json;

#[test]
fn a_cached_deployment_probe_checks_the_live_result_again() {
    // Given a pinned manual lane and a probe whose live result is controlled by a fixture
    let workspace = Workspace::copy();
    let executable = workspace.aside.path().join("orca-probe");
    let verdict = workspace.aside.path().join("verdict");
    std::fs::write(&verdict, "pass").unwrap();
    write_script(&executable, "test \"$*\" = '--ignored --test-threads=1' && test \"$(cat \"$PROBE_VERDICT\")\" = pass\n");
    std::fs::remove_file(workspace.bin.join("wf")).unwrap();
    std::os::unix::fs::symlink(wf_testkit::wf_binary(), workspace.bin.join("wf")).unwrap();
    write_script(&workspace.bin.join("cargo"), r#"case "$*" in *"--test deployed_verification --no-run"*) ;; *) exit 2;; esac
printf 'compiled probe\n' >> "$RAN_LOG"
printf '{"reason":"compiler-artifact","target":{"name":"deployed_verification"},"profile":{"test":true},"executable":"%s"}\n' "$PROBE_BIN"
"#);
    let plan = workspace.plan("deployment-verification", &["run:deployment-verification"], vec![json!({
        "kind": "deployment-verification", "lane": "deployment-verification",
        "nxTask": "crate-orca-serve:cargo-build-deployment-probe-orca-serve",
        "unit": "crate-orca-serve", "deploymentOwner": "crate-orca-serve",
        "crate": "orca-serve", "dir": "clis/orca-serve",
    })]);
    let env = [
        ("GITHUB_ACTIONS", "false"),
        ("RUSTC_WRAPPER", "sccache"),
        ("PROBE_VERDICT", verdict.to_str().unwrap()),
        ("PROBE_BIN", executable.to_str().unwrap()),
    ];

    // When the lane runs cold, Then it builds the executable and reports the live success
    let (result, calls) = workspace.run_lane("deployment-verification", &plan, &env);
    assert_eq!((result.exit_code, calls), (0, set(&["compiled probe"])), "{}\n{}", result.stdout, result.stderr);
    assert_eq!(last_line(&result)["kinds"][1]["verdict"], "pass");

    // When the live state changes and the executable is removed, Then Nx restores it and the failure is observed
    let artifact = workspace.path(".agents/tmp/deployment-probes/orca-serve");
    std::fs::remove_file(&artifact).unwrap();
    std::fs::write(&verdict, "fail").unwrap();
    let (result, calls) = workspace.run_lane("deployment-verification", &plan, &env);
    assert_eq!((result.exit_code, calls), (1, set(&[])), "{}\n{}", result.stdout, result.stderr);
    assert!(artifact.is_file());
    assert_eq!(last_line(&result)["kinds"][0]["verdict"], "pass");
    assert_eq!(last_line(&result)["kinds"][1]["verdict"], "fail");
}
