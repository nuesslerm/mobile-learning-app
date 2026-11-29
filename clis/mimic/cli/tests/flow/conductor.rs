use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const BOOTSTRAP: &str = "{\"protocol\":\"native-server-bootstrap-v1\",\"bearer\":\"fixture-canary\"}\n";

#[test]
fn conductor_reference_forwards_bootstrap_only_to_the_native_server() {
    // Given a disposable native server that checks the bootstrap sent on stdin.
    let fixture = tempfile::tempdir().unwrap();
    let native = fixture.path().join("conductor-native-server");
    std::fs::write(&native, "#!/usr/bin/env python3\nimport json, sys\nmsg = json.load(sys.stdin)\nassert msg['bearer'] == 'fixture-canary'\nprint('NATIVE_SERVER_MIGRATING_DATABASE')\nprint('NATIVE_SERVER_PORT=24832')\nprint('discard fixture-canary')\n").unwrap();
    std::fs::set_permissions(&native, std::fs::Permissions::from_mode(0o700)).unwrap();
    let bridge = bridge(fixture.path());

    // When the renderer starts the reference mode.
    let mut child = Command::new("python3").arg(bridge)
        .env("WF_CONDUCTOR_MODE", "reference").env("WF_CONDUCTOR_SESSION", fixture.path())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    child.stdin.take().unwrap().write_all(BOOTSTRAP.as_bytes()).unwrap();
    let result = child.wait_with_output().unwrap();

    // Then readiness reaches the renderer and the bearer never enters the reported port or bridge output.
    assert!(result.status.success());
    assert_eq!(result.stdout, b"NATIVE_SERVER_MIGRATING_DATABASE\nNATIVE_SERVER_PORT=24832\n");
    assert!(result.stderr.is_empty());
    assert_eq!(std::fs::read_to_string(fixture.path().join("native-port")).unwrap(), "24832");
}

#[test]
fn conductor_replay_and_mapper_report_the_candidate_port_without_starting_native() {
    // Given a copied bundle without a native server.
    let fixture = tempfile::tempdir().unwrap();
    let bridge = bridge(fixture.path());
    for mode in ["replay", "mapper"] {
        // When the renderer sends its bootstrap in each candidate mode.
        let mut child = Command::new("python3").arg(&bridge)
            .env("WF_CONDUCTOR_MODE", mode).env("WF_CONDUCTOR_SESSION", fixture.path())
            .env("WF_CONDUCTOR_PORT", "43917").stdin(Stdio::piped()).stdout(Stdio::piped())
            .spawn().unwrap();
        child.stdin.take().unwrap().write_all(BOOTSTRAP.as_bytes()).unwrap();
        let mut response = String::new();
        let read = BufReader::new(child.stdout.take().unwrap()).read_line(&mut response);
        child.kill().unwrap();
        child.wait().unwrap();

        // Then it sees the supplied port without a vendor native process or bootstrap values.
        assert!(read.unwrap() > 0);
        assert_eq!(response, "NATIVE_SERVER_PORT=43917\n");
        assert!(!fixture.path().join("native-port").exists());
    }
}

fn bridge(directory: &std::path::Path) -> std::path::PathBuf {
    let script = directory.join("wf-conductor-native");
    std::fs::write(&script, include_str!("../../src/conductor/native.py")).unwrap();
    script
}
