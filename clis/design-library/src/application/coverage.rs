//! What the showcase shows of the skin and the library holds of it: members no item shows, members not drawn, and
//! screens a crawl reaches that no state declares.
use super::ports::{Canvas, Showcase};
use super::{failed, Failure};
use crate::domain::library::fingerprint::APPEARANCES;
use crate::domain::screen::reach::{undeclared as reached, Crawl, Reached};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// The titles of the items the library holds whole: every declared state recorded as drawn, for each recorded skin in
/// both appearances.
fn held(showcase: &dyn Showcase, stored: &Value) -> Result<BTreeSet<String>, Failure> {
    let declared = showcase.declared()?;
    let skins: Vec<&String> = stored["skins"].as_object().map(|skins| skins.keys().collect()).unwrap_or_default();
    let recorded = |name: &str| APPEARANCES.iter().all(|(_, key)| skins.iter().all(|skin| stored[*key][skin.as_str()].get(name).is_some()));
    let whole = |item: &str| !skins.is_empty() && declared.iter().filter(|(of, _)| of == item).all(|(of, state)| recorded(&format!("{of}.{state}")));
    Ok(showcase.titles()?.into_iter().filter(|(item, _)| whole(item)).map(|(_, title)| title).collect())
}

pub fn coverage(canvas: &dyn Canvas, showcase: &dyn Showcase, usage: &'static str) -> Result<Value, Failure> {
    let (members, shown) = showcase.members()?;
    let held = held(showcase, &canvas.record(usage)?.stored)?;
    let names = |keep: &dyn Fn(&str) -> bool| -> Vec<&str> { members.iter().map(String::as_str).filter(|name| keep(name)).collect() };
    let missing = names(&|name| !shown.contains(name));
    let undrawn = names(&|name| shown.contains(name) && !held.contains(name));
    let drawn = members.len() - missing.len() - undrawn.len();
    Ok(json!({ "members": members.len(), "shown": members.len() - missing.len(), "drawn": drawn, "missing": missing, "undrawn": undrawn }))
}

pub fn undeclared(showcase: &dyn Showcase, export: &str, skin: &str, item: Option<&str>, budget: &str, keep: Option<&Path>) -> Result<Value, Failure> {
    let states: Vec<(String, String)> = showcase.declared()?.into_iter().filter(|(of, _)| item.is_none_or(|only| only == of)).collect();
    if states.is_empty() {
        return Err(failed(format!("no declared state of the item {}", item.unwrap_or_default()), "wf design coverage lists what the showcase shows"));
    }
    let (crawls, untried): (Vec<Crawl>, Vec<u64>) = showcase.crawl(export, skin, &states, budget, keep)?.into_iter().unzip();
    let screens: BTreeSet<&String> = crawls.iter().flat_map(|crawl| crawl.steps.iter().map(|(_, _, to)| to)).collect();
    let (left, found): (Vec<Reached>, Vec<Reached>) = reached(&crawls).into_iter().partition(|one| one.away);
    let told = |all: Vec<Reached>| -> Vec<Value> { all.into_iter().map(|one| json!({ "item": one.item, "from": one.from, "via": one.via, "screen": one.screen })).collect() };
    Ok(json!({ "skin": skin, "states": crawls.len(), "screens": screens.len(), "undeclared": told(found), "left": told(left), "untried": untried.iter().sum::<u64>(), "out": keep }))
}
