//! What the showcase shows of the skin: members no item shows, and screens a crawl reaches that no state declares.
use super::ports::Showcase;
use super::{failed, Failure};
use crate::domain::screen::reach::{undeclared as reached, Crawl, Reached};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

pub fn coverage(showcase: &dyn Showcase) -> Result<Value, Failure> {
    let (members, shown) = showcase.members()?;
    let missing: Vec<&str> = members.iter().map(String::as_str).filter(|name| !shown.contains(*name)).collect();
    Ok(json!({ "members": members.len(), "shown": members.len() - missing.len(), "missing": missing }))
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
