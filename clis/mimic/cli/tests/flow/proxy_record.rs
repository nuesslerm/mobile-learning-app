//! `wf mimic proxy record` and `wf mimic proxy replay` through the thin binary: a client's journey against a T3-shaped upstream
//! is recorded, the upstream is stopped, and a second client makes the journey against the cassette.
use crate::proxy_support::*;
use std::path::{Path, PathBuf};

const FIRST_RUN: [&str; 3] = ["1", "2", "6f1e6a2e-9d0b-4d7c-8a51-0c2a4b9f1e11"];
const SECOND_RUN: [&str; 3] = ["501", "502", "0b7c2f4d-1a3e-4f5a-9b6c-7d8e9f0a1b2c"];

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// The journey recorded into `<dir>/set`: what the client saw, what the verb printed and where the set is.
fn recorded(dir: &Path, upstream: &Upstream) -> (Seen, Ended, PathBuf) {
    let set = dir.join("set");
    let mut tool = Tool::start(dir, &["record", "--set", &text(&set), "--upstream", &format!("http://{}", upstream.addr)], &[]);
    let seen = journey(tool.addr, FIRST_RUN);
    (seen, tool.stop(), set)
}

#[test]
fn a_bound_loopback_source_records_http_and_websocket_traffic() {
    // Given a local upstream and an explicit source address for recorder connections.
    let dir = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let set = dir.path().join("set");
    let source = if cfg!(target_os = "linux") { "127.0.0.2" } else { "127.0.0.1" };
    let mut recorder = Tool::start(dir.path(), &[
        "record", "--set", &text(&set), "--upstream", &format!("http://{}", upstream.addr),
        "--upstream-source", source,
    ], &[]);

    // When the client completes the full HTTP and socket journey.
    let first = journey(recorder.addr, FIRST_RUN);
    let ended = recorder.stop();
    upstream.stop();

    // Then both types of exchange are present in the saved recording.
    assert_eq!(first.thread["messages"], messages());
    assert_eq!((ended.code, &ended.json["http"], &ended.json["ws"]), (0, &json!(4), &json!(1)));
}

#[test]
fn given_a_recorded_journey_when_the_server_is_stopped_and_a_second_client_makes_it_with_other_ids_then_it_sees_the_same_messages_and_nothing_reaches_the_server() {
    // Given a journey recorded against the upstream, which is then stopped
    let dir = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let (first, record, set) = recorded(dir.path(), &upstream);
    assert_eq!((record.code, &record.json["ok"], &record.json["kind"], &record.json["http"], &record.json["ws"]), (0, &json!(true), &json!("authored"), &json!(4), &json!(1)), "{}", record.stdout);
    upstream.stop();

    // When a second client makes the journey against the cassette, with request ids and a command id of its own
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set)], &[]);
    let second = journey(replay.addr, SECOND_RUN);
    let ended = replay.stop();

    // Then it sees the same thread and the same frames, in the same order, under its own ids
    assert_eq!(second.thread, first.thread);
    assert_eq!(second.thread["messages"], messages());
    assert_eq!(second.frames[0], json!({"_tag": "Chunk", "requestId": "501", "values": first.frames[0]["values"]}));
    assert_eq!((&second.frames[1]["_tag"], &second.frames[1]["requestId"]), (&json!("Exit"), &json!("502")));
    assert_eq!(second.frames[2], json!({"_tag": "Chunk", "requestId": "501", "values": [{"kind": "message", "role": "assistant", "text": "reply to: say hello"}]}));
    // and what it was handed are fixture values, never the upstream's credentials
    assert_eq!((second.token.as_str(), second.ticket.as_str()), ("fx-access-token-1", "fx-ticket-1"));
    assert_eq!((&second.session["user"], &second.session["sessionToken"], &second.session["home"]), (&json!("fixture user"), &json!("fx-session-token-1"), &json!("/fixture/home")));
    // and the replay opened no connection, and nothing reached the stopped server
    assert_eq!((ended.code, &ended.json["ok"], &ended.json["upstream_connections"], &ended.json["mismatch_count"]), (0, &json!(true), &json!(0), &json!(0)), "{}", ended.stdout);
    assert_eq!((&ended.json["http"]["matched"], &ended.json["ws"]["matched"], &ended.json["unused"]), (&json!(4), &json!(2), &json!([])), "{}", ended.stdout);
    assert_eq!(upstream.reached_after_stop(), 0);
}

#[test]
fn given_a_replay_when_a_client_asks_for_what_was_not_recorded_then_the_run_fails_with_the_route_the_method_and_the_place_in_the_cassette() {
    // Given a replay of a recorded journey, its upstream stopped
    let dir = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let (_, _, set) = recorded(dir.path(), &upstream);
    upstream.stop();
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set)], &[]);

    // When a client asks for a route, a method and a payload the recording does not have
    let (status, head, _) = http(replay.addr, "GET", "/api/unknown", &[], "");
    let mut socket = Client::open(replay.addr, "/ws?wsTicket=whatever-the-client-holds").expect("the socket opens");
    socket.send(&json!({"_tag": "Request", "id": "9", "tag": "thread.delete", "payload": {}}));
    let unknown_method = socket.closed_with();
    let mut socket = Client::open(replay.addr, "/ws?wsTicket=whatever-the-client-holds").expect("the socket opens");
    socket.send(&json!({"_tag": "Request", "id": "9", "tag": "orchestration.dispatchCommand", "payload": {"commandId": SECOND_RUN[2], "text": "say bye"}, "traceId": "trace-9"}));
    let changed_payload = socket.closed_with();
    let ended = replay.stop();

    // Then each is refused where the client can see it
    assert_eq!((status, head.to_lowercase().contains("x-mimic-mismatch")), (502, true), "{head}");
    assert_eq!((unknown_method, changed_payload), (Some(1011), Some(1011)));
    // and the run fails, naming what was asked and the nearest recording
    let mismatches = ended.json["mismatches"].as_array().expect("mismatches");
    assert_eq!((ended.code, &ended.json["ok"], mismatches.len()), (1, &json!(false), 3), "{}", ended.stdout);
    assert_eq!((&mismatches[0]["what"], &mismatches[1]["what"], &mismatches[2]["what"]), (&json!("GET /api/unknown"), &json!("thread.delete"), &json!("orchestration.dispatchCommand")));
    let nearest = &mismatches[2]["nearest"];
    assert_eq!((&nearest["interaction"], &nearest["cassette"], &nearest["diff"][0]["path"]), (&json!("c01"), &json!("interactions.jsonl:5"), &json!("payload.text")), "{nearest}");
    assert_eq!((&nearest["diff"][0]["expected"], &nearest["diff"][0]["actual"]), (&json!("say hello"), &json!("say bye")));
    // and still nothing left the machine
    assert_eq!((&ended.json["upstream_connections"], upstream.reached_after_stop()), (&json!(0), 0));
}

#[test]
fn given_fail_fast_when_a_request_mismatches_then_the_proxy_exits_before_its_deadline() {
    // Given a fresh replay with a deadline longer than the wait budget for a mismatch.
    let dir = tempfile::tempdir().unwrap();
    let set = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/plans/orca-mobile-interface/reference/t3/native-open-chat");
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set), "--fail-fast", "--duration", "6"], &[]);

    // When the client asks for a route outside the recording.
    let started = std::time::Instant::now();
    let (status, _, _) = http(replay.addr, "GET", "/api/not-recorded", &[], "");
    let ended = replay.wait();

    // Then the mismatch stops the replay without a signal or a full deadline wait.
    assert_eq!((status, ended.code, &ended.json["mismatch_count"]), (502, 1, &json!(1)));
    assert!(started.elapsed() < std::time::Duration::from_secs(3), "{}", ended.stdout);
}

#[test]
fn given_the_recorded_native_t3_set_when_it_is_replayed_then_it_answers_the_first_request_of_the_app_and_opens_no_connection() {
    // Given the committed recording of T3 Code against the pinned T3 server
    let dir = tempfile::tempdir().unwrap();
    let set = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/plans/orca-mobile-interface/reference/t3/native-open-chat");
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set)], &[]);

    // When a client asks what the app asks first, and for something the app never asked
    let (status, _, descriptor) = http(replay.addr, "GET", "/.well-known/t3/environment", &[], "");
    let (unknown, _, _) = http(replay.addr, "GET", "/api/not-recorded", &[], "");
    let ended = replay.stop();

    // Then the recorded server answers, as the pinned version, under a fixture name
    let descriptor: Value = serde_json::from_str(&descriptor).expect("the descriptor is JSON");
    assert_eq!((status, &descriptor["serverVersion"], &descriptor["label"]), (200, &json!("0.1.9"), &json!("fixture-host")));
    // and the request it never recorded fails the run, with no connection opened
    assert_eq!((unknown, ended.code, &ended.json["kind"], &ended.json["upstream_connections"], &ended.json["mismatch_count"]), (502, 1, &json!("recorded"), &json!(0), &json!(1)), "{}", ended.stdout);
}

#[test]
fn given_the_recorded_native_pairing_when_a_clean_client_pairs_then_it_can_open_the_socket_offline() {
    // Given the pinned app's pairing and first chat recording, with no upstream server.
    let dir = tempfile::tempdir().unwrap();
    let set = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/plans/orca-mobile-interface/reference/t3/native-pair-and-open");
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set)], &[]);

    // When a clean client discovers the server, exchanges a fresh grant, and gets a socket ticket.
    let (discovery, _, _) = http(replay.addr, "GET", "/.well-known/t3/environment", &[], "");
    let form = concat!(
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange&subject_token=TESTPAIR109X",
        "&subject_token_type=urn%3At3%3Aparams%3Aoauth%3Atoken-type%3Aenvironment-bootstrap",
        "&requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token",
        "&client_label=T3+Code+Mobile&client_device_type=mobile&client_os=iOS",
    );
    let (exchange, _, token) = http(replay.addr, "POST", "/oauth/token", &[("content-type", "application/x-www-form-urlencoded")], form);
    let token: Value = serde_json::from_str(&token).unwrap();
    let access = token["access_token"].as_str().unwrap();
    let auth = format!("Bearer {access}");
    let (ticket_status, _, _) = http(replay.addr, "POST", "/api/auth/websocket-ticket/rpc", &[("authorization", &auth)], "");
    let recorded = std::fs::read_to_string(set.join("interactions.jsonl")).unwrap();
    let socket = recorded.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()).find(|row| row["op"] == "ws").unwrap();
    let path = socket["steps"][0]["payload"]["path"].as_str().unwrap();
    let (route, query) = path.split_once('?').unwrap();
    let query = query.split('&').map(|entry| {
        if entry.starts_with("clientDevice=") { "clientDevice=second-disposable-device" } else { entry }
    }).collect::<Vec<_>>().join("&");
    let connection = Client::open(replay.addr, &format!("{route}?{query}")).expect("a re-paired device can connect");
    drop(connection);
    let ended = replay.stop();

    // Then the replay answers from the fixture and never calls back to the recording server.
    assert_eq!((discovery, exchange, ticket_status), (200, 200, 200));
    assert!(access.starts_with("fx-"));
    assert_eq!((ended.code, &ended.json["kind"], &ended.json["ws"]["connections"]), (0, &json!("recorded"), &json!(1)));
    assert_eq!((&ended.json["upstream_connections"], &ended.json["mismatch_count"]), (&json!(0), &json!(0)));
}

#[test]
fn given_a_set_that_holds_a_recording_when_another_is_recorded_into_it_then_it_is_refused() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let (_, _, set) = recorded(dir.path(), &upstream);
    let before = std::fs::read_to_string(set.join("interactions.jsonl")).unwrap();

    // When
    let again = run(&["record", "--set", &text(&set), "--upstream", &format!("http://{}", upstream.addr), "--duration", "1"]);

    // Then
    assert_eq!(again.code, 2, "{}", again.stdout);
    assert!(again.json["error"].as_str().unwrap().contains("holds a recording"), "{}", again.stdout);
    assert_eq!(std::fs::read_to_string(set.join("interactions.jsonl")).unwrap(), before);
}

#[test]
fn given_an_answer_the_proxy_cannot_read_when_the_run_ends_then_nothing_is_written() {
    // Given an upstream that compresses an answer whatever the client asked for
    let dir = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    *upstream.extra.lock().unwrap() = ("content-encoding: gzip\r\n".to_string(), vec![0x1f, 0x8b, 0x08, 0x00]);
    let set = dir.path().join("set");
    let mut tool = Tool::start(dir.path(), &["record", "--set", &text(&set), "--upstream", &format!("http://{}", upstream.addr)], &[]);

    // When
    http(tool.addr, "GET", "/api/extra", &[("accept-encoding", "gzip")], "");
    let ended = tool.stop();

    // Then
    assert_eq!((ended.code, &ended.json["ok"], &ended.json["wrote"]), (1, &json!(false), &json!([])), "{}", ended.stdout);
    assert!(ended.json["error"].as_str().unwrap().contains("encoded body"), "{}", ended.stdout);
    assert!(!set.join("cassette.json").exists() && !set.join("interactions.jsonl").exists());
    // and the recorder itself never asked the server to compress
    assert!(!upstream.asked_for_encoding.load(std::sync::atomic::Ordering::SeqCst));
}


#[test]
fn conductor_history_records_replays_and_reports_the_changed_reply() {
    // Given a Conductor-shaped fixture with a history subscription and a recorded response.
    let dir = tempfile::tempdir().unwrap();
    let reference = Upstream::start();
    let set = dir.path().join("conductor-history");
    let trace = dir.path().join("live.jsonl");
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--trace", &text(&trace),
        "--upstream", &format!("http://{}", reference.addr)], &[]);
    let read = |addr, request, channel| {
        let mut client = Client::open(addr, "/v1/events").unwrap();
        client.send(&json!({
            "type": "invoke", "id": request, "cmd": "get_history",
            "args": {"chatId": "fixture-chat", "channel": format!("__CHANNEL__:{channel}")},
        }));
        let message = client.read();
        let reply = client.read();
        assert_eq!(message["id"], channel);
        assert_eq!(reply["id"], request);
        assert_eq!(reply["ok"], true);
        client.close();
        let _ = client.closed_with();
        message["payload"]["messages"].clone()
    };
    let first = read(record.addr, 1, 20);
    // Before shutdown or cassette finalization, the live trace already links the invoke to its reply.
    let live = std::fs::read_to_string(&trace).unwrap();
    let rows: Vec<serde_json::Value> = live.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let invoke = rows.iter().find(|row| row["envelope"] == "conductor.invoke").expect("live native invoke");
    let answer = rows.iter().find(|row| row["envelope"] == "conductor.response.ok").expect("live native reply");
    assert_eq!(invoke["method"], "<method>");
    assert_eq!(invoke["request"], answer["request"]);
    assert_eq!(invoke["connection"], answer["connection"]);
    assert!(!live.contains("reply to: fixture history"));
    assert!(!live.contains("fixture-chat"));
    assert!(!set.join("cassette.json").exists());
    let captured = record.stop();
    assert_eq!(captured.code, 0, "{}", captured.stdout);
    reference.stop();

    // When a second renderer uses different IDs against the recorded history.
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set)], &[]);
    let reopened = read(replay.addr, 9, 208);
    let ended = replay.stop();

    // Then the message is visible to the same channel with zero mismatches or upstream dials.
    assert_eq!(reopened, first);
    assert_eq!(reopened[0]["text"], "reply to: fixture history");
    assert_eq!((ended.code, &ended.json["mismatch_count"], &ended.json["upstream_connections"]), (0, &json!(0), &json!(0)));
    assert_eq!(reference.reached_after_stop(), 0);

    // When another candidate changes only the history text, the diff names the invoke.
    let candidate = Upstream::start();
    candidate.wording.lock().unwrap().0 = "changed: ".into();
    let checked = run(&["check", &text(&set), "--addr", &candidate.addr.to_string(), "--settle-ms", "100"]);
    assert_eq!(checked.code, 1);
    assert_eq!(checked.json["first"]["what"], "get_history", "{}", checked.stdout);
    assert_eq!(checked.json["first"]["expected"], "reply to: fixture history");
    assert_eq!(checked.json["first"]["actual"], "changed: fixture history");
}

#[test]
fn replay_serves_a_fresh_expiry_from_an_old_cassette() {
    // Given a cassette recorded in 2000 with an expiry two minutes after its recording.
    let dir = tempfile::tempdir().unwrap();
    let upstream = Upstream::start();
    let set = dir.path().join("expiry");
    let recorded_expiry = 946_684_920_000_i64;
    *upstream.extra.lock().unwrap() = (String::new(), json!({
        "session": {"expiresAt": recorded_expiry},
        "createdAt": 946_684_800_000_i64,
    }).to_string().into_bytes());
    let mut record = Tool::start(dir.path(), &["record", "--set", &text(&set), "--upstream", &format!("http://{}", upstream.addr)], &[]);
    assert_eq!(http(record.addr, "GET", "/api/extra", &[], "").0, 200);
    assert_eq!(record.stop().code, 0);
    upstream.stop();
    let header_path = set.join("cassette.json");
    let mut header: Value = serde_json::from_slice(&std::fs::read(&header_path).unwrap()).unwrap();
    header["provenance"]["recorded_at"] = json!("2000-01-01T00:00:00Z");
    std::fs::write(header_path, header.to_string()).unwrap();
    std::fs::write(set.join("mimic.toml"), "rules = \"rules.json\"\n[proxy.replay]\nrebase_time = [\"expiresAt\"]\n").unwrap();

    // When a client replays the response today, with the original server stopped.
    let before = wf_kit::time::now_ms();
    let mut replay = Tool::start(dir.path(), &["replay", &text(&set)], &[]);
    let (status, _, body) = http(replay.addr, "GET", "/api/extra", &[], "");
    let after = wf_kit::time::now_ms();
    let session: Value = serde_json::from_str(&body).unwrap();
    let done = replay.stop();

    // Then only the configured expiry is shifted and the replay uses no upstream connection.
    assert_eq!(status, 200);
    assert!((before + 120_000..=after + 120_000).contains(&session["session"]["expiresAt"].as_i64().unwrap()), "{session}");
    assert_eq!(session["createdAt"], 946_684_800_000_i64);
    assert_eq!((done.code, &done.json["mismatch_count"], &done.json["upstream_connections"]), (0, &json!(0), &json!(0)));
}
