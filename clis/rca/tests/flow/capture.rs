use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn offline_screenshots_retain_the_original_path_after_relaunch() {
    // Given an offline device and a synthetic JPEG
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let image = dir.join("evidence.jpg");
    std::fs::write(&image, [255, 216, 255, 1]).unwrap();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_rca"))
            .args(["rca", "capture", "--url", "ws://127.0.0.1:0", "--directory"])
            .arg(dir)
            .env("RCA_BEARER", "offline-test")
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    // When each capture is submitted by a separate invocation, including a one-shot override
    let file = image.to_str().unwrap();
    let first = run(&["--new", file]);
    run(&["--at", "old-question", file]);
    std::fs::write(&image, [255, 216, 255, 2]).unwrap();
    run(&[file]);
    std::fs::remove_file(image).unwrap();
    let result = run(&["--flush"]);
    // Then the third capture still targets the first problem and the queue owns the bytes
    assert_eq!(result["queued"], 3);
    let path = dir.join("outbox.json");
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let bytes = std::fs::read(path).unwrap();
    let state: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let queue = &state["queue"];
    assert_eq!(queue[0]["id"], first["selected"]);
    assert_eq!(queue[1]["parent"], "old-question");
    assert_eq!(queue[2]["parent"], first["selected"]);
    assert_ne!(
        queue[0]["sources"][0]["image"],
        queue[2]["sources"][0]["image"]
    );
    assert_eq!(state["sequence"], 3);
    assert!(!String::from_utf8_lossy(&bytes).contains("offline-test"));
}

#[test]
fn cmla_fixtures_never_use_the_live_screenshot_queue() {
    // Given a test capture with an unavailable desktop client and no pending outbox
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    std::fs::write(dir.join("view.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    for args in [
        &["--ax", "page.json", "view.png"][..],
        &["--cmla-fixture", "--watch", "view.png"],
        &["--cmla-fixture", "--flush"],
        &["--cmla-fixture", "--directory", "out", "view.png"],
        &["--cmla-fixture", "--at", "previous", "view.png"],
        &["--cmla-fixture"],
        &["--cmla-fixture", "--ax", "page.json"],
    ] {
        // When an unsafe combination or missing runner prevents the one-shot test
        let result = Command::new(env!("CARGO_BIN_EXE_rca"))
            .current_dir(dir)
            .args(["rca", "capture", "--url", "ws://127.0.0.1:0"])
            .args(args)
            .env("HOME", dir)
            .env("RCA_BEARER", "fixture-test")
            .output()
            .unwrap();
        // Then the failure is reported without writing a queue or disclosing the credential
        assert!(!result.status.success());
        let reply: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(reply["ok"], false);
        assert!(reply["error"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(!reply.to_string().contains("fixture-test"));
        assert!(!dir.join("out").exists());
        assert!(!dir.join(".local").exists());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn cmla_fixtures_use_the_native_sender_and_honor_the_selected_answer() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde_json::{json, Value};
    use std::net::TcpListener;
    use std::time::Duration;

    // Given a debug-only CMLA runner, an isolated RCA socket, and two independent recorded channels
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let build = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cmla/build.sh");
    let output = waits::output(
        Command::new(build)
            .arg("--fixture")
            .env("CMLA_OUT", dir.join("clis/cmla/dist")),
        Duration::from_secs(90),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ax = json!({"scope":"document","blocks":[{"role":"AXStaticText","text":"  select the last item"}]});
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
    std::fs::write(dir.join("doc.json"), ax.to_string()).unwrap();
    std::fs::write(dir.join("view.png"), STANDARD.decode(png).unwrap()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let upstream = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for method in [
            "problem.capture",
            "problem.destination",
            "problem.capture",
            "problem.destination",
            "problem.capture",
        ] {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let request: Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(request["method"], method);
            let result = if method == "problem.destination" {
                json!({"selected":"previous"})
            } else {
                requests.push(request["params"].clone());
                json!({"id":"saved"})
            };
            socket
                .send(tungstenite::Message::text(
                    json!({"id":request["id"], "result":result}).to_string(),
                ))
                .unwrap();
        }
        requests
    });

    // When the same files are used alone and together, the first press explicitly starts a problem
    let run = |args: &[&str]| {
        let result = waits::output(
            Command::new(env!("CARGO_BIN_EXE_rca"))
                .current_dir(dir)
                .args(["rca", "capture", "--url", &url, "--cmla-fixture"])
                .args(args)
                .env("RCA_BEARER", "fixture-test"),
            Duration::from_secs(15),
        )
        .unwrap();
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    assert_eq!(run(&["--ax", "view.png"])["ok"], false);
    assert_eq!(run(&["doc.json"])["ok"], false);
    let replies = [
        run(&["--new", "--ax", "doc.json"]),
        run(&["view.png"]),
        run(&["--ax", "doc.json", "view.png"]),
    ];
    // Then each request has a fresh identity and its receipt may reference an earlier saved answer
    assert!(
        replies
            .iter()
            .all(|r| r["ok"] == true && r["receipt"] == "saved"),
        "{replies:?}"
    );
    let requests = upstream.join().unwrap();
    for (i, request) in requests.iter().enumerate() {
        let sources = request["sources"].as_array().unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(request["id"], replies[i]["id"]);
        assert_eq!(sources[0]["id"], request["id"]);
        assert_eq!(request["mode"], if i == 0 { "new" } else { "continue" });
        assert_eq!(
            request["parent"],
            if i == 0 {
                Value::Null
            } else {
                json!("previous")
            }
        );
        let meta = &sources[0]["desktop"];
        assert_eq!(meta["requested"], ["ax", "screenshot", "hybrid"][i]);
        assert_eq!(meta["ax"], if i == 1 { Value::Null } else { ax.clone() });
        assert_eq!(
            sources[0]["image"],
            if i == 0 {
                Value::Null
            } else {
                json!(format!("data:image/png;base64,{png}"))
            }
        );
        if i > 0 {
            assert_ne!(request["id"], requests[i - 1]["id"]);
        }
    }
}
