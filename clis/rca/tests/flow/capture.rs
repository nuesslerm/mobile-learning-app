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
