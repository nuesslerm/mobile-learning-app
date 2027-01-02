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
    let output = loop {
        let mut start = Command::new(&rca);
        start.env_remove("WF_RCA_LOCAL_LAUNCHER").args([
            "rca",
            "start",
            "--exec",
            "--workspace",
            "repo",
            "--root",
            "/tmp/example",
        ]);
        // A sibling test forking while the copy was open for writing makes the first exec fail with ETXTBSY; the window closes once that fork execs.
        match start.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::yield_now()
            }
            other => break other.unwrap(),
        }
    };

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

#[test]
fn traffic_follows_the_selected_target_and_preserves_every_line() {
    use std::io::Write;
    use std::os::unix::net::UnixListener;

    // Given a local monitor socket serving each supported target's schema
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let socket = UnixListener::bind(dir.path().join("traffic.sock")).unwrap();
    for (selector, schema) in [
        (&["--serve", "t3"][..], "t3-traffic/1"),
        (&["--serve", "orca"][..], "orca-traffic/1"),
        (&["--serve", "conductor"][..], "conductor-traffic/1"),
        (&["--exec"][..], "exec-traffic/1"),
        (&["--service"][..], "rca-service-traffic/1"),
    ] {
        let wire = format!("{{ \"event\":\"ready\", \"schema\":\"{schema}\" }}\n{{ \"event\":\"traffic\", \"text\": \"fixture\" }}\n");
        let sender = socket.try_clone().unwrap();
        let data = wire.clone();
        let writer = std::thread::spawn(move || {
            sender
                .accept()
                .unwrap()
                .0
                .write_all(data.as_bytes())
                .unwrap();
        });

        // When the CLI attaches with the selector
        let mut args = vec!["traffic", "--traffic-dir", dir.path().to_str().unwrap()];
        args.extend_from_slice(selector);
        let receipt = run(&args);

        // Then it keeps the original JSONL bytes
        writer.join().unwrap();
        assert!(
            receipt.status.success(),
            "{}",
            String::from_utf8_lossy(&receipt.stderr)
        );
        assert_eq!(receipt.stdout, wire.as_bytes());
    }
}

#[test]
fn given_redirected_output_when_showing_a_reader_invite_then_no_code_is_minted() {
    let output = run(&["pair", "--reader", "--show"]);
    assert_eq!(output.status.code(), Some(1));
    let report = answer(&output);
    assert!(report["error"].as_str().unwrap().contains("terminal"));
    assert!(report.get("code").is_none());
}
