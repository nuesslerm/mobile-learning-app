//! `wf design undeclared` with the real fuzzer and a real Chromium: `wf` is the one binary that holds both.
use crate::support::{repo_root, run_wf, RunOpts};
use serde_json::{json, Value};
use std::time::Duration;
use wf_harness::testing::{require_browser, BrowserSession};

// A showcase whose `menu` opens a panel its state `open` also starts with, and whose `row` shows details no state starts with.
const REACH_PAGE: &str = r#"<!doctype html><title>showcase</title><body style="margin:0"><script>
const asked = new URLSearchParams(location.search);
const box = document.createElement('div');
box.dataset.testid = 'ShowcaseSpecimen';
document.body.appendChild(box);
const part = (id) => { if (document.querySelector(`[data-testid=${id}]`)) return; const made = document.createElement('div'); made.dataset.testid = id; made.textContent = id; box.appendChild(made); };
const button = (label, run) => { const made = document.createElement('button'); made.textContent = label; made.setAttribute('aria-label', label); made.onclick = run; box.appendChild(made); };
if (asked.get('item') === 'menu') { button('Open', () => part('Panel')); if (asked.get('state') === 'open') part('Panel'); }
if (asked.get('item') === 'row') button('More', () => part('Details'));
</script>"#;

#[test]
fn given_states_a_crawl_can_leave_when_the_showcase_is_crawled_then_only_a_screen_no_declared_state_starts_on_is_reported() {
    // Given an export whose menu can be opened (a declared state) and whose row can show details (no declared state).
    require_browser();
    let s = BrowserSession::start("wf-design-undeclared-", "const s = require('node:http').createServer((_, r) => r.end('elsewhere')); s.listen(0, '127.0.0.1', () => console.log(s.address().port));");
    let export = s.root.path().join("dist");
    std::fs::create_dir_all(&export).unwrap();
    std::fs::write(export.join("showcase.html"), REACH_PAGE).unwrap();
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[\n  { id: 'menu', group: 'basics', title: 'Menu', states: ['closed', 'open'] },\n  { id: 'row', group: 'basics', title: 'Row', states: ['default'] },\n]").unwrap();
    let at = |path: &std::path::Path| path.display().to_string();
    let options = RunOpts::default().cwd(&repo_root()).timeout(Duration::from_secs(120)).env("WF_REGISTRY_DIR", &at(&s.reg_dir)).env("WF_BROWSER_DAEMON", "rust");
    let line = |args: &[&str]| {
        let ran = run_wf(args, &options);
        assert_eq!(ran.exit_code, 0, "{args:?}: {}{}", ran.stdout, ran.stderr);
        serde_json::from_str::<Value>(ran.stdout.trim().lines().last().unwrap()).unwrap()
    };

    // When the showcase is crawled in one skin.
    let result = line(&["design", "undeclared", "--export", &at(&export), "--skin", "orca", "--catalog", &at(&catalog)])["result"].clone();

    // Then the row's details are reported with the way there, the opened menu is not,
    assert_eq!((&result["states"], &result["left"]), (&json!(3), &json!([])), "{result}");
    let found = result["undeclared"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{result}");
    assert_eq!((&found[0]["item"], &found[0]["from"], &found[0]["via"]), (&json!("row"), &json!("default"), &json!(["More"])), "{result}");
    // and the session the crawl ran in is closed again.
    assert_eq!(line(&["browser", "list-devices"])["result"]["devices"], json!([]));
}
