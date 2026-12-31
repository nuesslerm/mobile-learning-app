//! What the showcase shows of the skin and the library holds of it: members no item shows, members not drawn, and
//! screens a crawl reaches that no state declares.
use super::ports::Showcase;
use super::{failed, Design, Failure};
use crate::domain::library::fingerprint::APPEARANCES;
use crate::domain::screen::reach::{undeclared as reached, Crawl, Reached};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use use_case::blocking::{Handler, Message};

/// The titles of the items the library holds whole: every declared state recorded as drawn, for each recorded skin in
/// both appearances.
fn held(showcase: &dyn Showcase, stored: &Value) -> Result<BTreeSet<String>, Failure> {
    let declared = showcase.declared()?;
    let skins: Vec<&String> = stored["skins"].as_object().map(|skins| skins.keys().collect()).unwrap_or_default();
    let recorded = |name: &str| APPEARANCES.iter().all(|(_, key)| skins.iter().all(|skin| stored[*key][skin.as_str()].get(name).is_some()));
    let whole = |item: &str| !skins.is_empty() && declared.iter().filter(|(of, _)| of == item).all(|(of, state)| recorded(&format!("{of}.{state}")));
    Ok(showcase.titles()?.into_iter().filter(|(item, _)| whole(item)).map(|(_, title)| title).collect())
}

/// Which members of the skin contract the showcase shows and the library holds.
pub struct MeasureCoverage {
    pub usage: &'static str,
}

impl Message for MeasureCoverage {
    type Output = Value;
    type Error = Failure;
}

impl Handler<MeasureCoverage> for Design {
    fn handle(&mut self, ask: MeasureCoverage) -> Result<Value, Failure> {
        let (members, shown) = self.showcase.members()?;
        let held = held(&*self.showcase, &self.canvas.record(ask.usage)?.stored)?;
        let names = |keep: &dyn Fn(&str) -> bool| -> Vec<&str> { members.iter().map(String::as_str).filter(|name| keep(name)).collect() };
        let missing = names(&|name| !shown.contains(name));
        let undrawn = names(&|name| shown.contains(name) && !held.contains(name));
        let drawn = members.len() - missing.len() - undrawn.len();
        Ok(json!({ "members": members.len(), "shown": members.len() - missing.len(), "drawn": drawn, "missing": missing, "undrawn": undrawn }))
    }
}

/// The screens a crawl of each declared state reaches that no state declares.
pub struct FindUndeclared<'a> {
    pub export: &'a str,
    pub skin: &'a str,
    /// The one showcase item whose states are crawled, when not all.
    pub item: Option<&'a str>,
    /// How many controls a crawl of one state tries.
    pub budget: &'a str,
    pub keep: Option<&'a Path>,
}

impl Message for FindUndeclared<'_> {
    type Output = Value;
    type Error = Failure;
}

impl Handler<FindUndeclared<'_>> for Design {
    fn handle(&mut self, ask: FindUndeclared<'_>) -> Result<Value, Failure> {
        let FindUndeclared { export, skin, item, budget, keep } = ask;
        let states: Vec<(String, String)> = self.showcase.declared()?.into_iter().filter(|(of, _)| item.is_none_or(|only| only == of)).collect();
        if states.is_empty() {
            return Err(failed(format!("no declared state of the item {}", item.unwrap_or_default()), "wf design coverage lists what the showcase shows"));
        }
        let (crawls, untried): (Vec<Crawl>, Vec<u64>) = self.showcase.crawl(export, skin, &states, budget, keep)?.into_iter().unzip();
        let screens: BTreeSet<&String> = crawls.iter().flat_map(|crawl| crawl.steps.iter().map(|(_, _, to)| to)).collect();
        let (left, found): (Vec<Reached>, Vec<Reached>) = reached(&crawls).into_iter().partition(|one| one.away);
        let told = |all: Vec<Reached>| -> Vec<Value> { all.into_iter().map(|one| json!({ "item": one.item, "from": one.from, "via": one.via, "screen": one.screen })).collect() };
        Ok(json!({ "skin": skin, "states": crawls.len(), "screens": screens.len(), "undeclared": told(found), "left": told(left), "untried": untried.iter().sum::<u64>(), "out": keep }))
    }
}
