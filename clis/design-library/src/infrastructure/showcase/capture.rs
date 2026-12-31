//! Capturing the showcase in a browser session: every state the catalog declares, in one skin, as the layer tree and the
//! screen shot the other design verbs read. The showcase is an address someone serves, or the route of a web export on
//! disk the run serves itself.
use crate::application::ports::{Shown, Sources};
use crate::application::{failed, Failure};
use harness_browser::driver::BrowserDevice;
use harness_core::device::{sel::Pattern, Device, Sel};
use harness_core::export_site;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

const CATALOG: &str = "frontend/libraries/skin/src/core/showcase/catalog.ts";
pub(crate) const SPECIMEN: &str = "ShowcaseSpecimen";
/// An item that draws on the whole page gives what it opens (a sheet, a dialog) a test id that starts with this.
const OVERLAY: &str = "ShowcaseOverlay";
/// How long a state may take to show its specimen, unless --timeout says otherwise.
const SHOWN_MS: u64 = 20_000;
/// How long a shown specimen may keep changing before the capture gives up on it.
const STILL_MS: u64 = 10_000;
/// Two reads with this long and no change of the page between them agree: the specimen has settled.
const QUIET_MS: u64 = 250;
const USAGE: &str = "wf design capture (--export <dir> | --url <showcase url>) --skin <id> --out <dir> [--scheme light|dark] [--device <name>]";

/// `<item>.<state>` for every state the catalog's source declares, in its order.
fn declared(catalog: &str) -> Vec<(String, String)> {
    let item = regex::Regex::new(r"\{\s*id:\s*'([^']+)'[^{}]*?states:\s*\[([^\]]*)\]").expect("a fixed pattern");
    let state = regex::Regex::new(r"'([^']+)'").expect("a fixed pattern");
    let states = |found: regex::Captures| -> Vec<(String, String)> { state.captures_iter(&found[2]).map(|one| (found[1].to_string(), one[1].to_string())).collect() };
    item.captures_iter(catalog).flat_map(states).collect()
}

/// The items whose states draw on the whole page: the catalog marks each `specimen: 'page'`.
fn paged(catalog: &str) -> Vec<String> {
    let item = regex::Regex::new(r"\{\s*id:\s*'([^']+)'[^{}]*?specimen:\s*'page'").expect("a fixed pattern");
    item.captures_iter(catalog).map(|found| found[1].to_string()).collect()
}

/// `(item, title)` of every item the catalog's source declares states for, in its order.
fn titled(catalog: &str) -> Vec<(String, String)> {
    let item = regex::Regex::new(r"\{\s*id:\s*'([^']+)'[^{}]*?title:\s*'([^']+)'[^{}]*?states:\s*\[").expect("a fixed pattern");
    item.captures_iter(catalog).map(|found| (found[1].to_string(), found[2].to_string())).collect()
}

/// The layers `read` asks for once two reads in a row agree, the page given the chance to change in between.
fn settled(device: &BrowserDevice, read: &Value) -> Result<Value, String> {
    let started = Instant::now();
    let mut last = device.layers(read)?;
    loop {
        device.wait_for_change(QUIET_MS, 0)?;
        let next = device.layers(read)?;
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
    /// The items whose specimen is read as the screen, with what the page draws outside its tree.
    paged: Vec<String>,
    shown_ms: u64,
    /// `&scheme=<light|dark>` when the run pins one; without it a state shows in the appearance the app prefers.
    scheme: String,
}

/// The catalog's source and where it was read from.
fn catalog(at: &Sources) -> Result<(String, std::path::PathBuf), Failure> {
    let catalog = at.catalog.as_ref().map(std::path::PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(CATALOG));
    let source = std::fs::read_to_string(&catalog).map_err(|e| failed(format!("cannot read {}: {e}", catalog.display()), "give --catalog the file that declares SHOWCASE_CATALOG"))?;
    Ok((source, catalog))
}

pub(crate) fn titles(at: &Sources) -> Result<Vec<(String, String)>, Failure> {
    Ok(titled(&catalog(at)?.0))
}

pub(crate) fn plan(at: &Sources) -> Result<Plan, Failure> {
    let (source, catalog) = catalog(at)?;
    let states = declared(&source);
    if states.is_empty() {
        return Err(failed(format!("{} declares no showcase state", catalog.display()), "declare states on a showcase item first"));
    }
    let scheme = at.scheme.as_ref().map(|one| format!("&scheme={one}")).unwrap_or_default();
    Ok(Plan { states, paged: paged(&source), shown_ms: at.shown_ms.unwrap_or(SHOWN_MS), scheme })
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

/// `work` on a headless session of the page alone that shows `scheme`, opened for it and closed after.
fn in_own_session<T>(scheme: &str, work: impl FnOnce(&BrowserDevice) -> Result<T, Failure>) -> Result<T, Failure> {
    let session = format!("design-{}", std::process::id());
    harness_browser::browser::open_plain_session(&session, scheme).map_err(|e| failed(e, "wf browser start"))?;
    let done = work(&BrowserDevice::attach(session.clone()));
    let _ = harness_browser::browser::close_session(&session);
    done
}

/// Every planned state of the showcase at `url` in one skin, written to `out`: the names captured and their layers added up.
fn capture_skin(device: &BrowserDevice, plan: &Plan, url: &str, skin: &str, out: &Path) -> Result<(Vec<String>, u64), Failure> {
    if device.framed().map_err(|e| failed(e, "wf browser start-device --plain --device <name>, or give no --device"))? {
        return Err(failed("the session shows the page inside a phone frame, so a screen shot of it is not the page", "give no --device, or open the session with wf browser start-device --plain"));
    }
    let with_id = |pattern: String| Ok::<Sel, Failure>(Sel { id: Some(Pattern::parse(&pattern).map_err(|e| failed(e, USAGE))?), ..Sel::default() });
    let (specimen, overlay) = (with_id(format!("^{SPECIMEN}$"))?, with_id(format!("^{OVERLAY}.*$"))?);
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
        let page = plan.paged.contains(item);
        if page && !device.wait_visibility(&overlay, true, plan.shown_ms).map_err(step)? {
            return Err(step(format!("nothing with a test id that starts with {OVERLAY} showed within {} ms", plan.shown_ms)));
        }
        let read = settled(device, &if page { json!({ "id": SPECIMEN, "page": true }) } else { json!({ "id": SPECIMEN }) }).map_err(step)?;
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

pub(crate) fn capture(at: &Sources, shown: &Shown, skin: &str, out: &Path) -> Result<(Vec<String>, u64), Failure> {
    let (site, url) = match shown {
        Shown::Url(url) => (None, url.to_string()),
        Shown::Export(dir) => served(dir).map(|(site, url)| (Some(site), url))?,
    };
    let result = plan(at).and_then(|plan| match &at.device {
        Some(named) => capture_skin(&BrowserDevice::attach(named.clone()), &plan, &url, skin, out),
        // A browser follows its own colour scheme where a page asks the system, so the session shows the asked one too.
        None => in_own_session(at.scheme.as_deref().unwrap_or("dark"), |device| capture_skin(device, &plan, &url, skin, out)),
    });
    if let Some(site) = site {
        site.stop();
    }
    result
}

/// Each skin's states in one appearance captured into `<out>/<skin>` from the export in `dir`, in a session this opens
/// and closes, so a caller needs no browser of its own.
pub(crate) fn capture_skins(at: &Sources, dir: &str, skins: &[String], scheme: &str, out: &Path) -> Result<(), Failure> {
    let plan = Plan { scheme: format!("&scheme={scheme}"), ..plan(at)? };
    let (site, url) = served(dir)?;
    let result = in_own_session(scheme, |device| {
        skins.iter().try_for_each(|skin| match capture_skin(device, &plan, &url, skin, &out.join(skin)) {
            Ok(_) => Ok(()),
            Err(failure) => Err(Failure { error: format!("{skin}: {}", failure.error), ..failure }),
        })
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

    #[test]
    fn given_a_catalog_with_an_item_that_draws_on_the_whole_page_when_read_then_that_item_alone_is_read_as_the_page() {
        // Given a catalog with a button, and a sheet marked as drawing on the page
        let catalog = "[\n  { id: 'button', group: 'basics', title: 'Button', states: ['primary'] },\n  { id: 'sheet', group: 'overlays', title: 'Sheet', specimen: 'page', states: ['compact'] },\n]";
        // When the items that draw on the page are read
        let items = paged(catalog);
        // Then the sheet is one, the button is not, and both keep their states
        assert_eq!(items, ["sheet"]);
        assert_eq!(declared(catalog).len(), 2);
    }
}
