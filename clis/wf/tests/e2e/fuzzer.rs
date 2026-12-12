use crate::support::{repo_root, run_wf, RunOpts};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use wf_harness::testing::{require_browser, BrowserSession};

#[test]
fn given_a_completed_browser_journey_when_packaged_then_screenshots_and_steps_are_preserved() {
    require_browser();
    let page = r#"<!doctype html><meta name="viewport" content="width=device-width, initial-scale=1">
<style>main{padding:80px 24px 24px;font-family:system-ui,sans-serif}</style>
<main></main><script>
document.querySelector('main').innerHTML = location.search ? '<h1>Review complete</h1>'
  : '<h1>Review fixture</h1><a data-testid="confirm" href="?confirm=1">Confirm review</a>';
</script>"#;
    let server = format!(
        "const s = require('node:http').createServer((_, r) => {{ r.writeHead(200, {{'Content-Type':'text/html'}}); r.end({}); }}); s.listen(0, '127.0.0.1', () => console.log(s.address().port));",
        json!(page)
    );
    let browser = BrowserSession::start("wf-fuzzer-artifact-", &server);
    browser.open("archive-fixture", json!({}));
    let registry = browser.reg_dir.display().to_string();
    let state: Value =
        serde_json::from_slice(&std::fs::read(browser.reg_dir.join("registry.json")).unwrap())
            .unwrap();
    let slot = state["slots"].as_object().unwrap().keys().next().unwrap();
    let options = RunOpts::default()
        .cwd(&repo_root())
        .timeout(Duration::from_secs(90))
        .env("WF_REGISTRY_DIR", &registry)
        .env("WF_BROWSER_SLOT", slot);
    let execute = |args: &[&str]| {
        let run = run_wf(args, &options);
        assert_eq!(run.exit_code, 0, "{args:?}: {}{}", run.stdout, run.stderr);
        serde_json::from_str::<Value>(run.stdout.trim().lines().last().unwrap()).unwrap()
    };

    let store = browser.root.path().join("store");
    let output = std::env::var_os("WF_FUZZER_EVIDENCE_DIR")
        .map_or_else(|| browser.root.path().join("evidence"), PathBuf::from);
    std::fs::create_dir_all(&output).unwrap();
    let catalog = browser.root.path().join("catalog.json");
    std::fs::write(
        &catalog,
        json!({"fixtures":[{"id":"archive-review","reset":browser.base,
        "screenshots":true,"settleMs":100,"journeys":{"confirm-review":"completion.json"},
        "actions":[{"verb":"tap-on","strategy":"id","selector":"confirm"}]}]})
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        browser.root.path().join("completion.json"),
        json!({"conditions":{"visible":{"text":"Review complete"}}}).to_string(),
    )
    .unwrap();
    let database = output.join("crawl.sqlite");
    let recording = output.join("recording.mp4");
    browser.result(&[
        "start-recording",
        recording.to_str().unwrap(),
        "--device",
        "archive-fixture",
    ]);
    let crawl = execute(&[
        "fuzzer",
        "crawl",
        "--device",
        "archive-fixture",
        "--platform",
        "browser",
        "--fixture",
        "archive-review",
        "--catalog",
        catalog.to_str().unwrap(),
        "--store",
        store.to_str().unwrap(),
        "--database",
        database.to_str().unwrap(),
        "--build",
        "archive-proof",
        "--journey",
        "confirm-review",
        "--traversal",
        "dfs",
        "--max-actions",
        "1",
    ]);
    browser.result(&["stop-recording", "--device", "archive-fixture"]);
    assert_eq!(crawl["journey"]["met"], true);
    let archive = output.join("screenshots.tar");
    let evidence = execute(&[
        "fuzzer",
        "dataset",
        "archive",
        "--store",
        store.to_str().unwrap(),
        "--out",
        archive.to_str().unwrap(),
    ]);
    assert_eq!(evidence["images"].as_array().unwrap().len(), 2);
    assert!(evidence["images"]
        .as_array()
        .unwrap()
        .iter()
        .all(|image| image["width"].as_u64().unwrap() >= 393));
    assert!(recording.metadata().unwrap().len() > 0);
    std::fs::write(
        output.join("report.json"),
        json!({ "crawl": crawl, "archive": evidence }).to_string(),
    )
    .unwrap();
}
