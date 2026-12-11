use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_rca");

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(["rca"]).args(args).output().unwrap()
}

fn answer(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn bare_status_reports_all_five_local_targets() {
    // Given a request for the local RCA stack
    let report = run(&["status"]);

    // Then every role has its own status, even on an idle host
    assert!(report.status.success(), "{}", answer(&report));
    let report = answer(&report);
    assert_eq!(report["schema"], "rca-local-status/1");
    for name in ["service", "exec", "t3", "orca", "conductor"] {
        assert!(report["targets"][name]["active"].is_boolean(), "{report}");
    }
}

#[test]
fn stop_requires_a_single_target_and_accepts_a_targeted_noop() {
    // Given a bare stop and a stop with conflicting targets
    for args in [
        &["stop"][..],
        &["stop", "--exec", "--service"][..],
        &["stop", "--serve", "unknown"][..],
    ] {
        // Then each request is rejected before selecting any process
        let rejected = run(args);
        assert_eq!(rejected.status.code(), Some(2));
        assert_eq!(answer(&rejected)["ok"], false);
    }

    // When the service is selected with a PID this CLI does not own
    let stopped = run(&["stop", "--service", "--pid", &i32::MAX.to_string()]);
    // Then the stop is an idempotent no-op
    assert!(stopped.status.success(), "{}", answer(&stopped));
    assert_eq!(answer(&stopped)["stopped"], json!([]));
}

#[test]
fn start_forwards_the_remaining_arguments_to_the_selected_binary() {
    // Given a standalone RCA CLI and an executor stub on PATH
    let dir = tempfile::tempdir().unwrap();
    let rca = dir.path().join("rca");
    std::fs::copy(BIN, &rca).unwrap();
    let executor = dir.path().join("rca-exec");
    std::fs::write(&executor, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
    std::fs::set_permissions(&executor, std::fs::Permissions::from_mode(0o755)).unwrap();

    // When the executor is started with its workspace options
    let output = Command::new(rca)
        .env_remove("WF_RCA_LOCAL_LAUNCHER")
        .args([
            "rca",
            "start",
            "--exec",
            "--workspace",
            "repo",
            "--root",
            "/tmp/example",
        ])
        .output()
        .unwrap();

    // Then the selected executor receives its original serve arguments
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "exec\nserve\n--workspace\nrepo\n--root\n/tmp/example\n"
    );
}
