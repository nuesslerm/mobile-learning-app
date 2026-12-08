//! `wf mimic proxy record --allow-host`: the explicit proxy. A client asks for an HTTPS host by name; an approved host is
//! intercepted under a disposable CA and recorded, anything else passes through unread, and what was not covered is said.
use crate::proxy::{head_of, socket, Client};
use crate::proxy_support::*;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use wf_testkit::MockHttps;

const BEARER: &str = "CANARY-TLS-BEARER-7c1d0e55a9";
const ISSUED: &str = "CANARY-TLS-ISSUED-TOKEN-41b2";

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// Asks the proxy for a tunnel to `target` and returns the open connection, or the status the proxy refused it with.
fn tunnel(proxy: SocketAddr, target: &str) -> Result<TcpStream, u16> {
    let mut stream = TcpStream::connect(proxy).expect("the proxy is listening");
    write!(stream, "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").expect("the request goes out");
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        head.push(byte[0]);
    }
    let status = String::from_utf8_lossy(&head).split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    if status == 200 { Ok(stream) } else { Err(status) }
}

/// One HTTPS request through the proxy by a client that trusts only the CA in `trusted`: the answer, or why TLS failed.
fn client_tls(proxy: SocketAddr, port: u16, trusted: &Path, alpn: &[&[u8]]) -> Result<rustls::StreamOwned<rustls::ClientConnection, TcpStream>, String> {
    let stream = tunnel(proxy, &format!("127.0.0.1:{port}")).map_err(|status| format!("the proxy answered {status}"))?;
    let mut roots = rustls::RootCertStore::empty();
    for certificate in CertificateDer::pem_file_iter(trusted).map_err(|e| e.to_string())? {
        roots.add(certificate.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|e| e.to_string())?.with_root_certificates(roots).with_no_client_auth();
    let name = ServerName::try_from("127.0.0.1").map_err(|e| e.to_string())?;
    config.alpn_protocols = alpn.iter().map(|name| name.to_vec()).collect();
    Ok(rustls::StreamOwned::new(rustls::ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?, stream))
}

fn https(proxy: SocketAddr, port: u16, trusted: &Path, request: &str) -> Result<String, String> {
    let mut tls = client_tls(proxy, port, trusted, &[])?;
    tls.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
    let mut answer = Vec::new();
    match tls.read_to_end(&mut answer) {
        Ok(_) => {}
        Err(_) if !answer.is_empty() => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

fn enroll(dir: &Path, mode: &str, proxy: SocketAddr, exported: &Path, trusted: &Path) -> serde_json::Value {
    use base64::Engine;

    let ready: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(format!("ready-{mode}.json"))).unwrap()).unwrap();
    let enrollment = &ready["enrollment"];
    let url = enrollment["url"].as_str().expect("the proxy advertises a certificate download");
    let path = url.strip_prefix(&format!("http://{proxy}")).expect("the download is on the proxy listener");
    let mut denied = TcpStream::connect(proxy).unwrap();
    write!(denied, "GET {path} HTTP/1.1\r\nHost: other.fixture.test\r\nConnection: close\r\n\r\n").unwrap();
    assert!(head_of(&mut denied).0.starts_with("HTTP/1.1 403"));
    let mut conn = TcpStream::connect(proxy).unwrap();
    write!(conn, "GET {path} HTTP/1.1\r\nHost: {proxy}\r\nConnection: close\r\n\r\n").unwrap();
    let (head, mut cert) = head_of(&mut conn);
    conn.read_to_end(&mut cert).unwrap();
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("application/x-x509-ca-cert") && head.contains("no-store"), "{head}");
    assert_eq!(enrollment["fingerprint"], mimic_core::json::sha256_label(&cert));
    let exported = CertificateDer::pem_file_iter(exported).unwrap().next().unwrap().unwrap();
    assert_eq!(cert, exported.as_ref());
    for key in ["install", "trust", "remove"] {
        assert!(enrollment[key].as_str().is_some_and(|s| !s.is_empty()), "{enrollment}");
    }
    let pem = base64::engine::general_purpose::STANDARD.encode(cert);
    std::fs::write(trusted, format!("-----BEGIN CERTIFICATE-----\n{pem}\n-----END CERTIFICATE-----\n")).unwrap();
    enrollment.clone()
}

fn ingest() -> String {
    let body = r#"{"event":"fixture"}"#;
    format!("POST /v1/ingest HTTP/1.1\r\nhost: 127.0.0.1\r\nauthorization: Bearer {BEARER}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
}

/// A plain server no test approved: it says back what it is told.
fn echo() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let addr = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut chunk = [0u8; 64];
            if let Ok(n) = stream.read(&mut chunk) {
                let _ = stream.write_all(&chunk[..n]);
            }
        }
    });
    addr
}

#[test]
fn given_a_private_run_root_when_a_recorder_restarts_then_each_launch_keeps_its_own_cassette_and_trace() {
    // Given an HTTPS fixture and a private parent for unattended runs
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    let run_root = dir.path().join("runs");
    std::fs::create_dir(&run_root).unwrap();
    std::fs::set_permissions(&run_root, std::fs::Permissions::from_mode(0o700)).unwrap();
    let host = format!("127.0.0.1:{}", upstream.port);
    let request = "GET /status HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";

    // When the same launch configuration starts two successive recordings
    let mut runs = Vec::new();
    for _ in 0..2 {
        let mut record = Tool::start(dir.path(), &["record", "--run-root", &text(&run_root), "--allow-host", &host, "--upstream-ca", &text(&upstream.ca)], &[]);
        let ready: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.path().join("ready-record.json")).unwrap()).unwrap();
        let set = Path::new(ready["set"].as_str().unwrap());
        let run = set.parent().unwrap();
        let ca = run.join("ca.pem");
        let trace = Path::new(ready["trace"].as_str().unwrap());
        assert!(https(record.addr, upstream.port, &ca, request).unwrap().starts_with("HTTP/1.1 200"));
        let result = record.stop();
        assert_eq!((result.code, &result.json["http"]), (0, &json!(1)), "{}", result.stdout);

        // Then the receipt names the live trace and the sealed cassette in its private run
        assert_eq!(std::fs::metadata(run).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(trace.parent(), Some(run));
        assert!(std::fs::read_to_string(trace).unwrap().contains("\"kind\":\"http.response\""));
        assert!(set.join("cassette.json").is_file());
        runs.push(run.to_path_buf());
    }
    assert_ne!(runs[0], runs[1]);
    assert!(runs[0].join("cassette/cassette.json").is_file());
}

#[test]
fn given_a_fixed_gateway_when_a_recorder_starts_and_stops_then_only_approved_connections_switch_routes() {
    // Given a fixed gateway and a stopped recorder
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    upstream.reply(&json!({"accepted": true}).to_string());
    let other = echo();
    let (set, ca) = (dir.path().join("set"), dir.path().join("mimic-ca.pem"));
    let host = format!("127.0.0.1:{}", upstream.port);
    let port = TcpListener::bind("127.0.0.1:0").unwrap();
    let recorder = port.local_addr().unwrap().to_string();
    drop(port);
    let port = TcpListener::bind("127.0.0.1:0").unwrap();
    let replay_endpoint = port.local_addr().unwrap().to_string();
    drop(port);
    let mode = dir.path().join("mode");
    let change_mode = |value| {
        let changed = run(&["mode", value, "--mode-file", &text(&mode)]);
        assert_eq!(changed.code, 0, "{}", changed.stdout);
    };
    change_mode("record");
    let mut gateway = Tool::start(dir.path(), &["gateway", "--recorder", &recorder, "--replay", &replay_endpoint, "--client-ip", "127.0.0.1", "--allow-host", &host, "--mode-file", &text(&mode)], &[]);

    // When the recorder starts and then stops, the client uses the same address throughout
    let request = "GET /status HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    let before = https(gateway.addr, upstream.port, &upstream.ca, request).unwrap();
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host, "--upstream-ca", &text(&upstream.ca), "--ca-out", &text(&ca), "--listen", &recorder], &[]);
    let during = https(gateway.addr, upstream.port, &ca, request).unwrap();
    let mut through = tunnel(gateway.addr, &other.to_string()).unwrap();
    through.write_all(b"unread").unwrap();
    let mut read = [0; 6];
    through.read_exact(&mut read).unwrap();
    drop(through);
    change_mode("pass-through");
    let bypass = https(gateway.addr, upstream.port, &upstream.ca, request).unwrap();
    let mut previous = tunnel(gateway.addr, &host).unwrap();
    previous.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    change_mode("replay");
    assert_eq!(previous.read(&mut read).unwrap(), 0);
    assert_eq!(tunnel(gateway.addr, &host).unwrap_err(), 502);
    let captured = record.stop();
    let replay_ca = dir.path().join("replay.pem");
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set), "--allow-host", &host, "--ca-out", &text(&replay_ca), "--listen", &replay_endpoint], &[]);
    let replayed = https(gateway.addr, upstream.port, &replay_ca, request).unwrap();
    let replay_result = replay.stop();
    change_mode("record");
    let after = https(gateway.addr, upstream.port, &upstream.ca, request).unwrap();

    // Then only the approved TLS request made while recording appears in the cassette
    assert!([before, during, bypass, replayed, after].iter().all(|answer| answer.starts_with("HTTP/1.1 200")));
    assert_eq!(&read, b"unread");
    assert_eq!(upstream.requests().len(), 4);
    assert_eq!((captured.code, &captured.json["http"]), (0, &json!(1)), "{}", captured.stdout);
    assert_eq!((replay_result.code, &replay_result.json["upstream_connections"]), (0, &json!(0)), "{}", replay_result.stdout);
    assert_eq!(gateway.stop().code, 0);
}

#[test]
fn given_an_approved_https_host_when_a_client_uses_the_explicit_proxy_then_it_is_recorded_under_the_test_ca_and_the_rest_is_named_as_gaps() {
    // Given an HTTPS fixture server, another server nobody approved, and a recording that may read the fixture host only
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    upstream.reply(&json!({"accepted": true, "access_token": ISSUED}).to_string());
    let other = echo();
    let (set, ca) = (dir.path().join("set"), dir.path().join("mimic-ca.pem"));
    let host = format!("127.0.0.1:{}", upstream.port);
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host, "--upstream-ca", &text(&upstream.ca), "--ca-out", &text(&ca)], &[]);

    // When a client that trusts the test CA posts to the fixture host,
    let answer = https(record.addr, upstream.port, &ca, &ingest()).expect("the request is answered");
    // and a client that trusts only the server's own CA tries the same,
    let distrusting = https(record.addr, upstream.port, &upstream.ca, &ingest());
    // and a client tunnels to the server nobody approved
    let mut through = tunnel(record.addr, &other.to_string()).expect("a tunnel");
    through.write_all(b"unread").unwrap();
    let mut said = [0u8; 6];
    through.read_exact(&mut said).unwrap();
    drop(through);
    let ended = record.stop();

    // Then the first client got the server's answer, and the server got its real credential
    assert!(answer.starts_with("HTTP/1.1 200") && answer.contains(ISSUED), "{answer}");
    assert_eq!(upstream.requests().iter().filter(|r| r.headers.get("authorization").map(String::as_str) == Some(&format!("Bearer {BEARER}"))).count(), 1);
    // and the second was not served, and the tunnel carried bytes the proxy did not read
    assert!(distrusting.is_err(), "{distrusting:?}");
    assert_eq!(&said, b"unread");
    // and the set holds the one exchange, by its full address, with fixture values for the credentials
    assert_eq!((ended.code, &ended.json["ok"], &ended.json["http"], &ended.json["interactions"]), (0, &json!(true), &json!(1), &json!(1)), "{}", ended.stdout);
    let cassette = std::fs::read_to_string(set.join("interactions.jsonl")).unwrap();
    assert!(cassette.contains(&format!("https://{host}/v1/ingest")) && cassette.contains("Bearer fx-authorization-1") && cassette.contains("fx-access-token-1"), "{cassette}");
    // and what was not covered is said: the client that rejected the CA, the host that passed through
    let gaps = &ended.json["gaps"];
    assert_eq!((&gaps["rejected_ca"][&host], &gaps["tunnelled"][&other.to_string()], &gaps["never_seen"]), (&json!(1), &json!(1), &json!([])), "{gaps}");
    // and no artifact holds a credential or a private key: the CA file is its certificate alone
    for (file, content) in files(dir.path()).into_iter().chain([("stdout".into(), ended.stdout.clone()), ("stderr".into(), ended.stderr.clone())]) {
        assert!(!content.contains("CANARY") && !content.contains("PRIVATE KEY"), "{} holds a credential or a key", file.display());
    }
    assert!(std::fs::read_to_string(&ca).unwrap().starts_with("-----BEGIN CERTIFICATE-----"));
}

#[test]
fn given_a_recording_made_through_the_explicit_proxy_when_it_is_replayed_with_the_server_gone_then_the_client_is_answered_and_every_other_host_is_refused() {
    // Given an HTTPS exchange recorded through the explicit proxy, and its server gone
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    upstream.reply(&json!({"accepted": true, "access_token": ISSUED}).to_string());
    let (set, ca, replay_ca) = (dir.path().join("set"), dir.path().join("mimic-ca.pem"), dir.path().join("replay-ca.pem"));
    let (port, host) = (upstream.port, format!("127.0.0.1:{}", upstream.port));
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host, "--upstream-ca", &text(&upstream.ca), "--ca-out", &text(&ca)], &[]);
    let trusted = dir.path().join("client-trust.pem");
    let record_enrollment = enroll(dir.path(), "record", record.addr, &ca, &trusted);
    https(record.addr, port, &trusted, &ingest()).expect("the request is answered");
    std::fs::write(&trusted, []).unwrap();
    assert!(https(record.addr, port, &trusted, &ingest()).unwrap_err().contains("UnknownIssuer"));
    let recorded = record.stop();
    assert_eq!(recorded.code, 0, "{}", recorded.stdout);
    assert_eq!(recorded.json["enrollment"], record_enrollment);
    assert_eq!(recorded.json["gaps"]["intercepted"][&host], 1);
    assert_eq!(recorded.json["gaps"]["rejected_ca"][&host], 1);
    drop(upstream);
    let other = echo();

    // When the set is replayed as an explicit proxy, a client repeats the request, and another asks for a host nobody approved
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set), "--allow-host", &host, "--ca-out", &text(&replay_ca)], &[]);
    let replay_enrollment = enroll(dir.path(), "replay", replay.addr, &replay_ca, &trusted);
    assert_ne!(record_enrollment["fingerprint"], replay_enrollment["fingerprint"]);
    let answer = https(replay.addr, port, &trusted, &ingest()).expect("the replay answers");
    std::fs::write(&trusted, []).unwrap();
    assert!(https(replay.addr, port, &trusted, &ingest()).unwrap_err().contains("UnknownIssuer"));
    let refused = tunnel(replay.addr, &other.to_string());
    let ended = replay.stop();

    // Then the client got the recorded answer with the fixture value, under the replay's own CA
    assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("fx-access-token-1"), "{answer}");
    // and the other host was refused, and nothing left the machine
    assert_eq!(refused.err(), Some(403));
    assert_eq!((ended.code, &ended.json["ok"], &ended.json["upstream_connections"], &ended.json["http"]["matched"]), (0, &json!(true), &json!(0), &json!(1)), "{}", ended.stdout);
    assert_eq!(ended.json["enrollment"], replay_enrollment);
    assert_eq!(ended.json["gaps"]["intercepted"][&host], 1);
    assert_eq!(ended.json["gaps"]["rejected_ca"][&host], 1);
    assert_eq!(&ended.json["gaps"]["refused"][&other.to_string()], &json!(1), "{}", ended.stdout);
}

#[test]
fn given_a_client_still_in_its_handshake_when_the_recorder_is_stopped_then_the_stop_waits_for_it_and_names_its_gap() {
    // Given an approved host and a client that holds a tunnel open without finishing the TLS handshake
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    let (set, ca) = (dir.path().join("set"), dir.path().join("mimic-ca.pem"));
    let host = format!("127.0.0.1:{}", upstream.port);
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host, "--upstream-ca", &text(&upstream.ca), "--ca-out", &text(&ca)], &[]);
    let held = tunnel(record.addr, &host).expect("a tunnel");

    // When the recorder is told to stop and the client gives up only after the proxy no longer accepts connections
    record.terminate();
    while TcpStream::connect(record.addr).is_ok() {
        std::thread::yield_now();
    }
    let ended_early = (0..25).any(|_| !record.running() || { std::thread::sleep(Duration::from_millis(20)); false });
    drop(held);
    let ended = record.wait();

    // Then the recorder had waited for that connection, so its rejection is in the gaps
    assert!(!ended_early, "the recorder ended with a client still in its handshake");
    assert_eq!(ended.code, 0, "{}", ended.stdout);
    assert_eq!(ended.json["gaps"]["rejected_ca"][&host], 1, "{}", ended.stdout);
}

#[test]
fn peer_scoped_proxy_restricts_ca_downloads_and_recording_to_the_selected_device() {
    // Given a fixture server and a listener restricted to its test device.
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    upstream.reply(&json!({"accepted": true}).to_string());
    let set = dir.path().join("set");
    let ca = dir.path().join("ca.pem");
    let trust = dir.path().join("trust.pem");
    let host = format!("127.0.0.1:{}", upstream.port);
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host,
        "--upstream-ca", &text(&upstream.ca), "--ca-out", &text(&ca), "--client-ip", "127.0.0.1"], &[]);

    // When an approved client enrolls, records the fixture, and requests a different host.
    enroll(dir.path(), "record", record.addr, &ca, &trust);
    assert!(https(record.addr, upstream.port, &trust, &ingest()).unwrap().starts_with("HTTP/1.1 200"));
    assert_eq!(tunnel(record.addr, "other.fixture.test:443").err(), Some(403));
    let recorded = record.stop();

    // Then only the approved upstream was reached.
    assert_eq!(recorded.code, 0, "{}", recorded.stdout);
    assert_eq!(recorded.json["upstream_connections"], 1);
    assert_eq!(recorded.json["gaps"]["refused"]["other.fixture.test:443"], 1);
    assert_eq!(recorded.json["gaps"]["tunnelled"], json!({}));
    drop(upstream);

    // And a replay exposed to another device closes this client's connection before reading any request.
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set), "--allow-host", &host,
        "--ca-out", &text(&ca), "--client-ip", "127.0.0.2"], &[]);
    let mut blocked = TcpStream::connect(replay.addr).unwrap();
    blocked.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    assert_eq!(blocked.read(&mut [0u8]).unwrap(), 0);
    let replayed = replay.stop();
    assert_eq!(replayed.code, 0, "{}", replayed.stdout);
    assert_eq!(replayed.json["upstream_connections"], 0);
    assert_eq!(replayed.json["mismatch_count"], 0);
}

#[test]
fn a_named_phone_ca_is_reused_by_separate_record_and_replay_processes() {
    // Given one enrolled phone and a fixture HTTPS origin.
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    upstream.reply(&json!({"accepted": true}).to_string());
    let (set, ca, trust, replay_ca) = (
        dir.path().join("set"), dir.path().join("ca.pem"), dir.path().join("trust.pem"),
        dir.path().join("replay-ca.pem"),
    );
    let host = format!("127.0.0.1:{}", upstream.port);
    let state = text(dir.path());
    let env = [("XDG_STATE_HOME", state.as_str())];
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host,
        "--upstream-ca", &text(&upstream.ca), "--ca-out", &text(&ca), "--client-ip", "127.0.0.1",
        "--ca-name", "fixture-phone"], &env);
    enroll(dir.path(), "record", record.addr, &ca, &trust);
    assert!(https(record.addr, upstream.port, &trust, &ingest()).unwrap().starts_with("HTTP/1.1 200"));
    let port = upstream.port;
    assert_eq!(record.stop().code, 0);
    drop(upstream);
    let ca_state = dir.path().join("wf/mimic-cas");
    assert_eq!(std::fs::metadata(&ca_state).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(std::fs::metadata(ca_state.join("fixture-phone.json")).unwrap().permissions().mode() & 0o777, 0o600);

    // When a fresh replay process starts, then the original trust still works with the source stopped.
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set), "--allow-host", &host,
        "--ca-out", &text(&replay_ca), "--client-ip", "127.0.0.1", "--ca-name", "fixture-phone"], &env);
    assert_eq!(std::fs::read(&ca).unwrap(), std::fs::read(&replay_ca).unwrap());
    assert!(!std::fs::read_to_string(&replay_ca).unwrap().contains("PRIVATE KEY"));
    assert!(https(replay.addr, port, &trust, &ingest()).unwrap().starts_with("HTTP/1.1 200"));
    let replayed = replay.stop();
    assert_eq!(replayed.code, 0, "{}", replayed.stdout);
    assert_eq!(replayed.json["mismatch_count"], 0);
    assert_eq!(replayed.json["upstream_connections"], 0);
}

#[test]
fn a_named_ca_requires_a_single_selected_peer() {
    let dir = tempfile::tempdir().unwrap();
    let set = dir.path().join("set");
    let ca = dir.path().join("ca.pem");
    let result = run(&["record", "--set", &text(&set), "--allow-host", "fixture.test",
        "--ca-out", &text(&ca), "--ca-name", "fixture-phone"]);
    assert_eq!(result.code, 2, "{}", result.stdout);
    assert!(result.json["error"].as_str().unwrap().contains("--client-ip"));
    assert!(!ca.exists());
}

#[test]
fn a_peer_scoped_listener_requires_a_specific_private_address_and_fixture_hosts() {
    let dir = tempfile::tempdir().unwrap();
    let set = dir.path().join("set");
    let ca = dir.path().join("ca.pem");
    for (listen, peer) in [("0.0.0.0:0", "192.168.2.3"), ("192.168.2.2:0", "8.8.8.8")] {
        let result = run(&["record", "--set", &text(&set), "--allow-host", "fixture.test",
            "--ca-out", &text(&ca), "--listen", listen, "--client-ip", peer]);
        assert_eq!(result.code, 2, "{}", result.stdout);
        assert!(result.json["error"].as_str().unwrap().contains("private or link-local"));
        assert!(!ca.exists());
    }
    let reverse = run(&["record", "--set", &text(&set), "--upstream", "http://127.0.0.1:8123",
        "--listen", "192.168.2.2:0", "--client-ip", "192.168.2.3"]);
    assert_eq!(reverse.code, 2, "{}", reverse.stdout);
    assert!(reverse.json["error"].as_str().unwrap().contains("explicit fixture hosts"));
}

#[test]
fn given_a_server_whose_certificate_does_not_validate_when_a_client_asks_for_it_then_nothing_is_sent_to_it_and_the_gap_is_named() {
    // Given an HTTPS server under a CA the recording was not told to trust
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    let (set, ca) = (dir.path().join("set"), dir.path().join("mimic-ca.pem"));
    let host = format!("127.0.0.1:{}", upstream.port);
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--allow-host", &host, "--ca-out", &text(&ca)], &[]);

    // When a client posts to it through the proxy
    let answer = https(record.addr, upstream.port, &ca, &ingest()).expect("the proxy answers");
    let ended = record.stop();

    // Then the client is told the server could not be reached, and the server never saw the request
    assert!(answer.starts_with("HTTP/1.1 502"), "{answer}");
    assert!(upstream.requests().is_empty());
    assert_eq!(&ended.json["gaps"]["untrusted_upstream"][&host], &json!(1), "{}", ended.stdout);
}

#[test]
fn given_a_tls_websocket_when_connected_through_the_explicit_proxy_then_it_records_and_replays_offline() {
    let dir = tempfile::tempdir().unwrap();
    let (set, ca, replay_ca, upstream_ca) = (dir.path().join("set"), dir.path().join("proxy.pem"), dir.path().join("replay.pem"), dir.path().join("upstream.pem"));
    let pki = wf_testkit::pki::ca_and_localhost_leaf();
    std::fs::write(&upstream_ca, pki.ca_pem).unwrap();
    let cert = CertificateDer::from_pem_slice(pki.cert_pem.as_bytes()).unwrap();
    let key = PrivateKeyDer::from_pem_slice(pki.key_pem.as_bytes()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = Arc::new(rustls::ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert], key).unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let target = listener.local_addr().unwrap();
    let host = target.to_string();
    let upstream = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(config).unwrap(), stream);
        let (head, rest) = head_of(&mut tls);
        assert!(head.starts_with("GET /v1/socket HTTP/1.1"), "{head}");
        tls.write_all(b"HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n").unwrap();
        socket(tls, rest);
    });

    let exchange = |proxy, trust: &Path| {
        let tls = client_tls(proxy, target.port(), trust, &[b"http/1.1"]).unwrap();
        let mut ws = Client::upgrade(tls, "/v1/socket");
        ws.send(&json!({"_tag":"Request","id":"fixture-1","tag":"thread.list","payload":{}}));
        let chunk = ws.read();
        let exit = ws.read();
        ws.close();
        (chunk, exit)
    };
    let mut record = Tool::start(dir.path(), &["record","--set",&text(&set),"--allow-host",&host,"--upstream-ca",&text(&upstream_ca),"--ca-out",&text(&ca)], &[]);
    let trusted = dir.path().join("client-trust.pem");
    enroll(dir.path(), "record", record.addr, &ca, &trusted);
    let (chunk, exit) = exchange(record.addr, &trusted);
    std::fs::remove_file(&trusted).unwrap();
    assert_eq!(chunk["values"][0]["text"], "the server's own text");
    assert_eq!(exit["exit"]["_tag"], "Success");
    upstream.join().unwrap();
    let ended = record.stop();
    assert_eq!((ended.code, &ended.json["ws"]), (0, &json!(1)), "{}", ended.stdout);

    let mut replay = Tool::start(dir.path(), &["replay",&text(&set),"--allow-host",&host,"--ca-out",&text(&replay_ca)], &[]);
    enroll(dir.path(), "replay", replay.addr, &replay_ca, &trusted);
    assert_eq!(exchange(replay.addr, &trusted), (chunk, exit));
    let mut h2 = client_tls(replay.addr, target.port(), &replay_ca, &[b"h2"]).unwrap();
    assert!(h2.conn.complete_io(&mut h2.sock).is_err());
    drop(h2);
    std::fs::remove_file(&trusted).unwrap();
    let ended = replay.stop();
    assert_eq!((ended.code, &ended.json["upstream_connections"]), (0, &json!(0)), "{}", ended.stdout);
    assert_eq!(ended.json["gaps"]["unsupported_alpn"][&host], 1, "{}", ended.stdout);
}

#[test]
fn given_a_tls_client_that_only_offers_http2_when_intercepted_then_the_report_names_the_protocol_gap() {
    let dir = tempfile::tempdir().unwrap();
    let upstream = MockHttps::start();
    let host = format!("127.0.0.1:{}", upstream.port);
    let (set, ca) = (dir.path().join("set"), dir.path().join("proxy.pem"));
    let mut record = Tool::start(dir.path(), &["record","--set",&text(&set),"--allow-host",&host,"--upstream-ca",&text(&upstream.ca),"--ca-out",&text(&ca)], &[]);
    let mut tls = client_tls(record.addr, upstream.port, &ca, &[b"h2"]).unwrap();
    assert!(tls.conn.complete_io(&mut tls.sock).is_err());
    drop(tls);
    let ended = record.stop();
    let gaps = &ended.json["gaps"];
    assert!(upstream.requests().is_empty());
    assert_eq!(gaps["unsupported_alpn"][&host], 1, "{gaps}");
    assert!(gaps["rejected_ca"].get(&host).is_none(), "{gaps}");
    assert_eq!(gaps["never_seen"], json!([]));
}
