//! Crawling the showcase: the fuzzer walks every declared state from its own page, and each walk comes back as the
//! steps it took.
use crate::application::{failed, Failure};
use crate::domain::screen::reach::Crawl;
use crate::infrastructure::showcase::capture::{served, SPECIMEN};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const USAGE: &str = "wf design undeclared --export <dir> --skin <id> [--item <id>] [--max-actions <n>] [--out <dir>]";
/// A crawl of one state's page that has not answered by now is stuck.
const CRAWL: Duration = Duration::from_secs(180);
const NEXT: &str = "open the state's page yourself (wf browser open-link) and look at it: wf browser hierarchy";

fn read(file: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} is not JSON: {e}", file.display()))
}

/// The fuzzer's fixture for one state: its page, ready once the specimen shows, every named control on it offered.
fn fixture(name: &str, url: &str) -> Value {
    let shown = json!({ "verb": "assert-visible", "strategy": "id", "selector": SPECIMEN });
    json!({ "id": name, "reset": url, "discoverVisible": true, "settleMs": 250, "resetActions": [shown] })
}

/// One state crawled by `wf fuzzer crawl` in the open session: its graph, and how many controls it did not get to try.
fn crawled(exe: &Path, session: &str, name: &str, catalog: &Path, store: &Path, budget: &str) -> Result<(Value, u64), String> {
    let at = |path: &Path| path.display().to_string();
    let args = ["fuzzer", "crawl", "--platform", "browser", "--device", session, "--fixture", name, "--build", "showcase", "--max-actions", budget];
    let ran = waits::output(Command::new(exe).args(args).args(["--catalog", &at(catalog), "--store", &at(store)]).env("WF_FUZZER_TELEMETRY", "off"), CRAWL)
        .map_err(|e| format!("the crawl did not finish: {e}"))?;
    let said = String::from_utf8_lossy(&ran.stdout);
    let answer: Value = serde_json::from_str(said.trim().lines().last().unwrap_or_default()).map_err(|_| format!("the crawl answered {} {}", said.trim(), String::from_utf8_lossy(&ran.stderr).trim()))?;
    if answer["ok"] != json!(true) {
        return Err(answer["error"].as_str().map(str::to_string).unwrap_or_else(|| answer.to_string()));
    }
    let graph = read(Path::new(answer["graph"].as_str().unwrap_or_default()))?;
    Ok((graph, answer["coverage"]["pending"].as_u64().unwrap_or_default()))
}

/// The crawl's graph as the steps it took, each control by the name it was offered under.
fn crawl_of(graph: &Value, store: &Path, item: &str, state: &str) -> Result<Crawl, String> {
    let mut crawl = Crawl { item: item.into(), state: state.into(), start: graph["start"].as_str().unwrap_or_default().into(), steps: Vec::new(), away: Default::default() };
    for (screen, actions) in graph["screens"].as_object().into_iter().flatten() {
        for (key, targets) in actions.as_object().into_iter().flatten() {
            let via = graph["actions"][key]["selector"].as_str().unwrap_or(key);
            crawl.steps.extend(targets.as_object().into_iter().flatten().map(|(to, _)| (screen.clone(), via.to_string(), to.clone())));
        }
        let seen = read(&store.join("observations").join(format!("{}.json", graph["observations"][screen].as_str().unwrap_or_default())))?;
        let shows = |row: &Value| row["id"] == json!(SPECIMEN) && row["visible"] != json!(false);
        if !seen["elements"]["dom"].as_array().is_some_and(|rows| rows.iter().any(shows)) {
            crawl.away.insert(screen.clone());
        }
    }
    Ok(crawl)
}

/// Every state crawled from its page under `url`, in a headless session of the page alone that this opens and closes.
fn crawl_states(states: &[(String, String)], url: &str, skin: &str, out: &Path, budget: &str) -> Result<Vec<(Crawl, u64)>, Failure> {
    let name = |(item, state): &(String, String)| format!("{item}.{state}");
    let fixtures: Vec<Value> = states.iter().map(|one| fixture(&name(one), &format!("{url}?item={}&skin={skin}&state={}", one.0, one.1))).collect();
    let (catalog, store) = (out.join("catalog.json"), out.join("store"));
    std::fs::create_dir_all(out)
        .and_then(|()| std::fs::write(&catalog, json!({ "fixtures": fixtures }).to_string()))
        .map_err(|e| failed(format!("cannot write {}: {e}", catalog.display()), "give --out a directory that can be written"))?;
    let exe = std::env::current_exe().map_err(|e| failed(format!("cannot find the wf binary: {e}"), USAGE))?;
    let session = format!("design-{}", std::process::id());
    harness_browser::browser::open_plain_session(&session, "dark").map_err(|e| failed(e, "wf browser start"))?;
    let crawls = states.iter().map(|one| {
        let step = |error: String| failed(format!("{}: {error}", name(one)), NEXT);
        let (graph, untried) = crawled(&exe, &session, &name(one), &catalog, &store, budget).map_err(step)?;
        Ok((crawl_of(&graph, &store, &one.0, &one.1).map_err(step)?, untried))
    });
    let crawls = crawls.collect();
    let _ = harness_browser::browser::close_session(&session);
    crawls
}

/// The states crawled from the export in `dir`, the crawl's files kept under `keep` when given.
pub(crate) fn crawl(dir: &str, skin: &str, states: &[(String, String)], budget: &str, keep: Option<&Path>) -> Result<Vec<(Crawl, u64)>, Failure> {
    let out = keep.map(Path::to_path_buf).unwrap_or_else(|| std::env::temp_dir().join(format!("wf-design-undeclared-{}", std::process::id())));
    let (site, url) = served(dir)?;
    let crawls = crawl_states(states, &url, skin, &out, budget);
    site.stop();
    if keep.is_none() {
        let _ = std::fs::remove_dir_all(&out);
    }
    crawls
}
