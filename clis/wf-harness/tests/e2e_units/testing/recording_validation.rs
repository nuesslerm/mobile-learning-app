use crate::browser_support::{parse, line, browser_session, serve_page};
use crate::support::{run_wf, RunOpts};
use serde_json::json;
use std::path::Path;
use std::process::Command;

#[test]
fn check_taps_finds_the_tap_indicator_in_a_recording_for_each_logged_tap() {
    assert!(Command::new("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success()), "ffmpeg is not installed (CI installs it in the e2e jobs' setup)");
    // Given a one-second clip with a tap-indicator-blue dot, and its tap log beside it
    let dir = tempfile::Builder::new().prefix("wf-flow-check-taps-").tempdir().unwrap();
    let video = dir.path().join("clip.mp4");
    assert!(Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=white:s=200x200:d=1:r=10", "-vf", "drawbox=x=40:y=40:w=30:h=30:color=0x2f7dff:t=fill", "-pix_fmt", "yuv420p"]).arg(&video).status().unwrap().success());
    let taps = |list: &[(u32, u32, u32)]| std::fs::write(dir.path().join("clip.inputs.jsonl"), list.iter().map(|(t, x, y)| json!({ "kind": "tap", "t": t, "x": x, "y": y }).to_string() + "\n").collect::<String>()).unwrap();
    let check = |path: &Path, extra: &[&str]| {
        let mut args = vec!["browser", "check-taps", path.to_str().unwrap()];
        args.extend_from_slice(extra);
        run_wf(&args, &RunOpts::default().cwd(dir.path()).env("WF_REGISTRY_DIR", &dir.path().join("registry").display().to_string()))
    };

    // When the only tap is on the dot
    taps(&[(200, 55, 55)]);
    let pass = check(&video, &["--json"]);
    // Then it passes, with no daemon running
    assert_eq!((pass.exit_code, line(&pass)["result"].clone()), (0, json!({ "taps": 1, "dotsFound": 1, "pass": true, "missing": [] })));

    // When a second tap is away from the dot, and when the recording is not there
    taps(&[(200, 55, 55), (400, 150, 150)]);
    let fail = check(&video, &["--inputs", &dir.path().join("clip.inputs.jsonl").display().to_string()]);
    let missing = check(&dir.path().join("nope.mp4"), &[]);
    // Then it fails naming the tap's time with the check as evidence, or names the missing file
    let failed = line(&fail);
    assert_eq!((fail.exit_code, failed["error"].clone(), failed["evidence"]["missing"][0].as_f64()), (1, json!("1 of 2 taps show a dot; no dot for the taps at 400 ms"), Some(400.0)));
    assert!(missing.exit_code == 1 && line(&missing)["error"].as_str().unwrap().contains("video-check: no file at"), "{}", missing.stdout);
}

#[test]
fn given_a_browser_flow_when_a_request_fails_then_the_report_orders_the_tap_response_and_timeout() {
    let page = r#"<!doctype html><button data-testid="run" style="margin:60px" onclick="fetch('/runs?private=hidden#client').then(() => this.textContent = 'Finished')">Run</button>"#;
    let server = serve_page(page).replace(
        "r.writeHead(200",
        "if (q.url.startsWith('/runs?')) { r.writeHead(503); r.end('private body'); return; } r.writeHead(200",
    );
    let s = browser_session("wf-browser-failure-timeline-", &server);
    let script = s.repo.join("failure.lua");
    std::fs::write(&script, format!("device:open_link('{}')\ndevice:tap_on({{id='run'}})\ndevice:extended_wait_until{{visible={{id='never'}}, timeout=500}}", s.base)).unwrap();

    let run = s.wf_env(&["test", script.to_str().unwrap(), "--no-record", "--test-output-dir", "rec"], &[("WF_WAIT_DIAGNOSE_MS", "100")]);

    assert_eq!(run.exit_code, 1, "{}{}", run.stdout, run.stderr);
    let report = parse(&std::fs::read_to_string(s.repo.join("rec/report.json")).unwrap());
    let timeline = &report["evidence"][0]["browserTimeline"];
    let rows = timeline.as_array().unwrap_or_else(|| panic!("missing browser timeline in wait evidence: {}", report["message"]));
    let tap = rows.iter().position(|row| row["kind"] == "tap" && row["action"].as_u64().is_some()).unwrap();
    let response = rows.iter().position(|row| row["kind"] == "response" && row["method"] == "GET" && row["path"] == "/runs" && row["status"] == 503).unwrap();
    let timeout = rows.iter().position(|row| row["kind"] == "timeout" && row["timeoutMs"] == 500).unwrap();
    assert!(tap < response && response < timeout, "{timeline}");
    assert!(rows[tap..=timeout].windows(2).all(|pair| pair[0]["at"].as_i64().unwrap() <= pair[1]["at"].as_i64().unwrap()));
    assert!(!timeline.to_string().contains("private"), "{timeline}");
    let html = std::fs::read_to_string(s.repo.join("rec/report.html")).unwrap();
    assert!(html.contains("Browser activity") && html.contains("status 503"), "{timeline}");
}
