//! `wf design capture`: every showcase state the catalog declares, captured in one skin from the showcase in an open
//! browser session: the layer tree and the screen shot the other design verbs read. The showcase is an address someone
//! serves (`--url`), or the route of a web export on disk the run serves itself (`--export`).
use harness_browser::driver::{browser_session, BrowserDevice};
use crate::infrastructure::figma::{failed, Failure};
use harness_core::device::{sel::Pattern, Device, Sel};
use harness_core::export_site;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};
use wf_kit::args::{Parsed, Positional, Spec};

const CATALOG: &str = "frontend/libraries/skin/src/core/showcase/catalog.ts";
pub(crate) const SPECIMEN: &str = "ShowcaseSpecimen";
/// How long a state may take to show its specimen, unless --timeout says otherwise.
const SHOWN_MS: u64 = 20_000;
/// How long a shown specimen may keep changing before the capture gives up on it.
const STILL_MS: u64 = 10_000;
/// Two reads with this long and no change of the page between them agree: the specimen has settled.
const QUIET_MS: u64 = 250;
const USAGE: &str = "wf design capture (--export <dir> | --url <showcase url>) --skin <id> --out <dir> [--scheme light|dark] [--device <name>]";
pub(crate) const SPEC: Spec = Spec { values: &["url", "export", "skin", "out", "scheme", "device", "catalog", "timeout"], positional: Positional::None, ..Spec::NONE };

/// `<item>.<state>` for every state the catalog's source declares, in its order.
fn declared(catalog: &str) -> Vec<(String, String)> {
    let item = regex::Regex::new(r"\{\s*id:\s*'([^']+)'[^{}]*?states:\s*\[([^\]]*)\]").expect("a fixed pattern");
    let state = regex::Regex::new(r"'([^']+)'").expect("a fixed pattern");
    let states = |found: regex::Captures| -> Vec<(String, String)> { state.captures_iter(&found[2]).map(|one| (found[1].to_string(), one[1].to_string())).collect() };
    item.captures_iter(catalog).flat_map(states).collect()
}

/// The specimen's layers once two reads in a row agree, the page given the chance to change in between.
fn settled(device: &BrowserDevice) -> Result<Value, String> {
    let started = Instant::now();
    let specimen = json!({ "id": SPECIMEN });
    let mut last = device.layers(&specimen)?;
    loop {
        device.wait_for_change(QUIET_MS, 0)?;
        let next = device.layers(&specimen)?;
        if next == last {
            return Ok(next);
        }
        if started.elapsed() > Duration::from_millis(STILL_MS) {
            return Err(format!("the specimen was still changing after {STILL_MS} ms"));
        }
        last = next;
    }
}

/// What one run captures in every skin: the declared states, and how long each may take to show.
pub(crate) struct Plan {
    pub(crate) states: Vec<(String, String)>,
    shown_ms: u64,
    /// `&scheme=<light|dark>` when the run pins one; without it a state shows in the appearance the app prefers.
    scheme: String,
}

pub(crate) fn plan(p: &Parsed) -> Result<Plan, Failure> {
    let shown_ms = match p.val("timeout").map(str::parse::<u64>) {
        Some(Ok(ms)) => ms,
        Some(Err(_)) => return Err(failed("--timeout wants milliseconds", USAGE)),
        None => SHOWN_MS,
    };
    let scheme = match p.val("scheme") {
        Some(one @ ("light" | "dark")) => format!("&scheme={one}"),
        Some(_) => return Err(failed("--scheme wants light or dark", USAGE)),
        None => String::new(),
    };
    let catalog = p.val("catalog").map(std::path::PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(CATALOG));
    let source = std::fs::read_to_string(&catalog).map_err(|e| failed(format!("cannot read {}: {e}", catalog.display()), "give --catalog the file that declares SHOWCASE_CATALOG"))?;
    let states = declared(&source);
    if states.is_empty() {
        return Err(failed(format!("{} declares no showcase state", catalog.display()), "declare states on a showcase item first"));
    }
    Ok(Plan { states, shown_ms, scheme })
}

/// The export's showcase route, served on a free loopback port until the server is stopped.
pub(crate) fn served(dir: &str) -> Result<(export_site::ExportServer, String), Failure> {
    if !Path::new(dir).join("showcase.html").is_file() {
        return Err(failed(format!("{dir} holds no showcase.html"), "wf test prepare --web builds the export in frontend/mla-tamagui/dist"));
    }
    let site = export_site::serve(Path::new(dir), export_site::BASE_PATH, 0).map_err(|e| failed(e, USAGE))?;
    let url = format!("{}/showcase", site.base_url);
    Ok((site, url))
}

/// Every planned state of the showcase at `url` in one skin, written to `out`: the names captured and their layers added up.
fn capture_skin(device: &BrowserDevice, plan: &Plan, url: &str, skin: &str, out: &Path) -> Result<(Vec<String>, u64), Failure> {
    let specimen = Sel { id: Some(Pattern::parse(&format!("^{SPECIMEN}$")).map_err(|e| failed(e, USAGE))?), ..Sel::default() };
    std::fs::create_dir_all(out).map_err(|e| failed(format!("cannot create {}: {e}", out.display()), "give --out a directory that can be written"))?;
    let (mut captured, mut layers) = (Vec::new(), 0);
    for (item, state) in &plan.states {
        let name = format!("{item}.{state}");
        let step = |error: String| failed(format!("{name}: {error}"), "open the state's page yourself (wf browser open-link) and look at it: wf browser hierarchy");
        let joint = if url.contains('?') { '&' } else { '?' };
        device.open_link(&format!("{url}{joint}item={item}&skin={skin}&state={state}{}", plan.scheme)).map_err(step)?;
        if !device.wait_visibility(&specimen, true, plan.shown_ms).map_err(step)? {
            return Err(step(format!("no {SPECIMEN} showed within {} ms", plan.shown_ms)));
        }
        let read = settled(device).map_err(step)?;
        let text = serde_json::to_string_pretty(&read).map_err(|e| step(e.to_string()))?;
        let file = out.join(format!("{name}.json"));
        std::fs::write(&file, text + "\n").map_err(|e| step(format!("cannot write {}: {e}", file.display())))?;
        // A state taller than the screen is cut off by the page: the screen grows to its last row and the inset below it.
        let reach = read["origin"]["y"].as_f64().unwrap_or_default() * 2.0 + read["root"]["height"].as_f64().unwrap_or_default();
        device.picture(&out.join(format!("{name}.png")).display().to_string(), Some(reach)).map_err(step)?;
        layers += read["layers"].as_u64().unwrap_or_default();
        captured.push(name);
    }
    Ok((captured, layers))
}

pub(crate) fn capture(p: &Parsed) -> Result<Value, Failure> {
    let (Some(skin), Some(out)) = (p.val("skin"), p.val("out")) else {
        return Err(failed("want --skin <id> and --out <dir>", USAGE));
    };
    let (site, url) = match (p.val("url"), p.val("export")) {
        (Some(url), None) => (None, url.to_string()),
        (None, Some(dir)) => served(dir).map(|(site, url)| (Some(site), url))?,
        _ => return Err(failed("want one of --export <dir> and --url <showcase url>", USAGE)),
    };
    let result = plan(p).and_then(|plan| {
        let session = browser_session(p.val("device")).map_err(|(_, e)| failed(e, "wf browser start-device --device <name>, then pass --device <name>"))?;
        capture_skin(&BrowserDevice::attach(session), &plan, &url, skin, Path::new(out))
    });
    if let Some(site) = site {
        site.stop();
    }
    let (captured, layers) = result?;
    Ok(json!({ "skin": skin, "out": out, "states": captured.len(), "captured": captured, "layers": layers }))
}

/// Each skin's states captured into `<out>/<skin>` from the export in `dir`, in a headless dark session of the page alone
/// that this opens and closes, so a caller needs no browser of its own.
pub(crate) fn capture_skins(p: &Parsed, dir: &str, skins: &[String], out: &Path) -> Result<(), Failure> {
    let plan = plan(p)?;
    let (site, url) = served(dir)?;
    let session = format!("design-{}", std::process::id());
    let result = harness_browser::browser::open_plain_session(&session, "dark").map_err(|e| failed(e, "wf browser start")).and_then(|_| {
        let device = BrowserDevice::attach(session.clone());
        let captured = skins.iter().try_for_each(|skin| match capture_skin(&device, &plan, &url, skin, &out.join(skin)) {
            Ok(_) => Ok(()),
            Err(failure) => Err(Failure { error: format!("{skin}: {}", failure.error), ..failure }),
        });
        let _ = harness_browser::browser::close_session(&session);
        captured
    });
    site.stop();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_catalog_when_its_states_are_read_then_each_declared_state_is_named_in_order_and_stateless_items_are_left_out() {
        // Given a catalog with an item of two states, one without states and one whose entry spans lines
        let catalog = "export const SHOWCASE_CATALOG: ShowcaseItemMeta[] = [\n  { id: 'icon', group: 'basics', title: 'Icon', states: ['default', 'filled'] },\n  { id: 'text', group: 'basics', title: 'Text' },\n  {\n    id: 'tab-dock',\n    group: 'navigation',\n    title: 'TabDock',\n    states: ['five-tabs'],\n  },\n];";
        // When its states are read
        let states = declared(catalog);
        // Then each declared state is there with its item, in the catalog's order
        let named: Vec<String> = states.iter().map(|(item, state)| format!("{item}.{state}")).collect();
        assert_eq!(named, ["icon.default", "icon.filled", "tab-dock.five-tabs"]);
    }
}
