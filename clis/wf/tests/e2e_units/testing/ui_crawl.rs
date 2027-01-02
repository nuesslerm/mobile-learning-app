use crate::support::{repo_root, run_wf, RunOpts};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use wf_harness::testing::{require_browser, BrowserSession};

#[test]
fn given_a_completed_browser_journey_when_packaged_then_screenshots_and_steps_are_preserved() {
    require_browser();
    let revision = tempfile::tempdir().unwrap();
    let changed = revision.path().join("changed");
    let page = r#"<!doctype html><meta name="viewport" content="width=device-width, initial-scale=1">
<style>main{padding:80px 24px 24px;font-family:system-ui,sans-serif}</style>
<main></main><script>
document.querySelector('main').innerHTML = location.search ? '<h1>Review complete</h1>'
  : '<h1>Review fixture</h1><a data-testid="confirm" href="?confirm=1">Confirm review</a>';
</script>"#;
    let server = format!(
        "const s = require('node:http').createServer((_, r) => {{ r.writeHead(200, {{'Content-Type':'text/html'}}); const page = {}; r.end(require('node:fs').existsSync({}) ? page.replace('Review complete', 'Review updated') : page); }}); s.listen(0, '127.0.0.1', () => console.log(s.address().port));",
        json!(page),
        json!(changed)
    );
    let browser = BrowserSession::start("wf-ui-artifact-", &server);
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
    let output = std::env::var_os("WF_UI_EVIDENCE_DIR")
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
        json!({"conditions":{"any":[{"visible":{"text":"Review complete"}},{"visible":{"text":"Review updated"}}]}}).to_string(),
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
    let args = [
        "ui",
        "crawl",
        "--device",
        "archive-fixture",
        "--platform",
        "browser",
        "--fixture",
        "archive-review",
        "--catalog",
        catalog.to_str().unwrap(),
        "--build",
        "archive-proof",
        "--journey",
        "confirm-review",
        "--traversal",
        "dfs",
        "--max-actions",
        "1",
    ];
    let original_args = [
        args.as_slice(),
        &["--store", store.to_str().unwrap(), "--database", database.to_str().unwrap()],
    ]
    .concat();
    let crawl = execute(&original_args);
    browser.result(&["stop-recording", "--device", "archive-fixture"]);
    assert_eq!(crawl["journey"]["met"], true);
    let archive = output.join("screenshots.tar");
    let evidence = execute(&[
        "ui",
        "crawl",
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

    let probe_database = browser.root.path().join("drift.sqlite");
    std::fs::copy(&database, &probe_database).unwrap();
    let probe_store = browser.root.path().join("drift-store");
    let probe_args = [
        args.as_slice(),
        &["--store", probe_store.to_str().unwrap(), "--database", probe_database.to_str().unwrap()],
    ]
    .concat();
    std::fs::write(changed, "").unwrap();
    let destination = crawl["journey"]["screen"].as_str().unwrap();
    let failure = run_wf(&[probe_args.as_slice(), &["--replay-to", destination]].concat(), &options);
    assert_ne!(failure.exit_code, 0);
    assert!(
        format!("{}{}", failure.stdout, failure.stderr).contains("Checkpoint expected screen"),
        "{}{}",
        failure.stdout,
        failure.stderr
    );
    let resumed = execute(&probe_args);
    assert_eq!(resumed["journey"]["met"], true);
    assert_ne!(resumed["journey"]["screen"], destination);
    assert_eq!(resumed["journey"]["route"].as_array().unwrap().len(), 1);
    std::fs::write(
        output.join("report.json"),
        json!({ "crawl": crawl, "archive": evidence, "resumedAfterDrift": resumed["journey"] }).to_string(),
    )
    .unwrap();
}
