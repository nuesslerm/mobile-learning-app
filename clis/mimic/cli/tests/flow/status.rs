use crate::{
    proxy_support::{http, Tool, Upstream, TOKEN},
    support::mimic,
};
use std::net::{TcpListener, TcpStream};

#[test]
fn status_distinguishes_a_live_gateway_from_its_saved_configuration() {
    // Given a gateway and a connected client
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("phone-gateway");
    std::fs::create_dir(&state).unwrap();
    let mode = state.join("mode");
    std::fs::write(&mode, "pass-through\n").unwrap();
    let recorder = TcpListener::bind("127.0.0.1:0").unwrap();
    let recorder_address = recorder.local_addr().unwrap().to_string();
    let mut gateway = Tool::start(
        &state,
        &[
            "gateway",
            "--client-ip",
            "127.0.0.1",
            "--recorder",
            &recorder_address,
            "--allow-host",
            "fixture.example",
            "--mode-file",
            mode.to_str().unwrap(),
        ],
        &[],
    );
    let address = gateway.addr.to_string();
    let client = TcpStream::connect(gateway.addr).unwrap();

    // When the status report inspects the running gateway
    let report = || {
        mimic(
            &["status", "--state-dir", root.path().to_str().unwrap()],
            &[],
        )
    };
    let live = report();
    assert_eq!(live.code, 0, "{}", live.stderr);
    assert_eq!(live.json["schema"], "mimic-status/1");
    let jobs = live.json["jobs"].as_array().unwrap();
    let row = jobs.iter().find(|row| row["listen"] == address).unwrap();
    assert_eq!(row["job"], "proxy gateway");
    assert_eq!(row["mode"], "pass-through");
    assert_eq!(row["approvedHosts"], serde_json::json!(["fixture.example"]));
    assert!(row["tcp"]["established"].as_u64().unwrap() >= 1);
    assert_eq!(row["state"], "connected");
    assert_eq!(live.json["savedGateways"][0]["state"], "connected");

    // Then stopping the gateway leaves saved configuration but no running job
    drop(client);
    assert_eq!(gateway.stop().code, 0);
    let stopped = report();
    assert_eq!(stopped.code, 0);
    assert!(!stopped.json["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["listen"] == address));
    assert_eq!(stopped.json["savedGateways"][0]["state"], "stopped");
}

#[test]
fn status_reports_recent_recording_activity_without_dumping_captured_values() {
    // Given a recorder writing a live trace
    let root = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let set = root.path().join("cassette");
    let trace = root.path().join("trace.jsonl");
    let mut recorder = Tool::start(
        &root.path(),
        &[
            "record",
            "--upstream",
            &format!("http://{}", upstream.addr),
            "--set",
            set.to_str().unwrap(),
            "--trace",
            trace.to_str().unwrap(),
        ],
        &[],
    );
    let address = recorder.addr.to_string();
    let report = || {
        mimic(
            &["status", "--state-dir", root.path().to_str().unwrap()],
            &[],
        )
    };
    let before = report();
    let active = before.json["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["listen"] == address)
        .unwrap();
    assert_eq!(active["trace"]["lastEventAtMs"], serde_json::Value::Null);
    assert_eq!(active["state"], "listening");

    // When a request goes through the recorder
    let authorization = format!("Bearer {TOKEN}");
    assert_eq!(
        http(
            recorder.addr,
            "GET",
            "/api/extra",
            &[("Authorization", &authorization)],
            ""
        )
        .0,
        200
    );

    // Then the report shows observed traffic without requiring an active connection
    let observed = report();
    let job = observed.json["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["listen"] == address)
        .unwrap();
    assert_eq!(job["job"], "proxy record");
    assert!(job["trace"]["lastEventAtMs"].as_u64().unwrap() > 0);
    assert!(!observed.json.to_string().contains(TOKEN));
    let _ = recorder.stop();
}

#[test]
fn stop_finalizes_the_recording_and_waits_for_the_listener_to_close() {
    // Given a recorder that has captured traffic and an unrelated listener
    let root = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let set = root.path().join("cassette");
    let mut recorder = Tool::start(
        root.path(),
        &[
            "record",
            "--upstream",
            &format!("http://{}", upstream.addr),
            "--set",
            set.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(http(recorder.addr, "GET", "/api/extra", &[], "").0, 200);
    let pid = recorder.pid().to_string();

    // When the recorder is stopped through the CLI
    let stop = || mimic(&["stop", "--pid", &pid], &[]);
    let stopped = stop();

    // Then the cassette is finalized, the port is closed, and another stop is safe
    assert_eq!(stopped.code, 0, "{} {}", stopped.json, stopped.stderr);
    assert_eq!(stopped.json["schema"], "mimic-stop/1");
    assert_eq!(stopped.json["stopped"][0]["pid"], recorder.pid());
    assert!(TcpStream::connect(recorder.addr).is_err());
    let recorded = recorder.wait();
    assert_eq!(recorded.code, 0, "{} {}", recorded.stdout, recorded.stderr);
    assert!(set.join("cassette.json").is_file());
    assert_eq!(http(upstream.addr, "GET", "/api/extra", &[], "").0, 200);
    let idle = stop();
    assert_eq!(idle.code, 0, "{} {}", idle.json, idle.stderr);
    assert_eq!(idle.json["stopped"], serde_json::json!([]));
}
