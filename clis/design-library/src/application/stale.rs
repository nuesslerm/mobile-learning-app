//! Whether the canvas was drawn from what the app renders now: each skin's states against the record of what was drawn,
//! and the showcase's sources against the hash they had then.
use super::ports::{Canvas, Showcase};
use super::{failed, Failure};
use crate::domain::library::fingerprint::fingerprint;
use crate::domain::library::tree::State;
use serde_json::{json, Map, Value};
use std::path::Path;

pub struct Stale<'a> {
    pub layers: Option<&'a Path>,
    pub export: Option<&'a str>,
    pub skin: Option<&'a str>,
    pub sources: bool,
    pub write: bool,
    /// Where the captures of an export are kept, when they are.
    pub keep: Option<&'a Path>,
    pub usage: &'static str,
}

/// One skin's captures against its record: which states differ, are not recorded, or are recorded and no longer captured.
fn behind(stored: &mut Value, skin: &str, all: &[State], write: bool) -> Value {
    let now: Map<String, Value> = all.iter().map(|s| (format!("{}.{}", s.item, s.state), json!(fingerprint(s, skin)))).collect();
    let before = stored["skins"][skin].as_object().cloned().unwrap_or_default();
    let changed: Vec<&String> = now.iter().filter(|(name, print)| before.get(*name).is_some_and(|old| old != *print)).map(|(name, _)| name).collect();
    let new: Vec<&String> = now.keys().filter(|name| !before.contains_key(*name)).collect();
    let gone: Vec<&String> = before.keys().filter(|name| !now.contains_key(*name)).collect();
    let result = json!({ "skin": skin, "states": all.len(), "stale": changed, "new": new, "gone": gone });
    if write {
        stored["skins"][skin] = Value::Object(now);
    }
    result
}

/// Every recorded skin, or the one named, captured from the export and compared with its record.
fn behind_in_export(showcase: &dyn Showcase, stored: &mut Value, export: &str, ask: &Stale) -> Result<Value, Failure> {
    let recorded = || stored["skins"].as_object().map(|skins| skins.keys().cloned().collect()).unwrap_or_default();
    let skins: Vec<String> = ask.skin.map_or_else(recorded, |one| vec![one.to_string()]);
    if skins.is_empty() {
        return Err(failed("the record names no skin", "name the skin to capture with --skin <id>"));
    }
    let captured = showcase.capture_skins(export, &skins, ask.keep)?;
    let compared: Vec<Value> = skins.iter().zip(&captured).map(|(skin, all)| behind(stored, skin, all, ask.write)).collect();
    let count = |skin: &Value| ["stale", "new", "gone"].iter().map(|key| skin[*key].as_array().map_or(0, Vec::len)).sum::<usize>();
    Ok(json!({ "behind": compared.iter().map(count).sum::<usize>(), "skins": compared }))
}

/// Whether the record's source roots hash as they did when the library was recorded; nothing when it names no roots.
fn sources(showcase: &dyn Showcase, stored: &Value) -> Result<Option<Value>, Failure> {
    let roots: Vec<String> = stored["sources"]["roots"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    if roots.is_empty() {
        return Ok(None);
    }
    let (hash, files) = showcase.source_hash(&roots)?;
    let recorded = &stored["sources"]["hash"];
    Ok(Some(json!({ "changed": *recorded != json!(hash), "hash": hash, "recorded": recorded, "files": files })))
}

pub fn stale(canvas: &dyn Canvas, showcase: &dyn Showcase, ask: &Stale) -> Result<Value, Failure> {
    let mut record = canvas.record(ask.usage)?;
    let write = ask.write;
    let mut result = match (ask.layers, ask.export, ask.skin) {
        (None, None, None) if ask.sources && !write => json!({}),
        (Some(layers), None, Some(skin)) => behind(&mut record.stored, skin, &showcase.captured(layers)?, write),
        (None, Some(export), _) => behind_in_export(showcase, &mut record.stored, export, ask)?,
        _ => return Err(failed("want --export <dir>, --layers <dir> with --skin <id>, or --sources alone", ask.usage)),
    };
    match sources(showcase, &record.stored)? {
        Some(report) => {
            // Only a record of every skin speaks for the sources as a whole.
            if write && ask.export.is_some() && ask.skin.is_none() {
                record.stored["sources"]["hash"] = report["hash"].clone();
            }
            result["sources"] = report;
        }
        None if ask.sources => return Err(failed(format!("{} names no sources.roots", record.file.display()), "list the folders the showcase is rendered from under sources.roots")),
        None => {}
    }
    result["fingerprints"] = json!(record.file);
    result["written"] = json!(write);
    if write {
        canvas.keep(&record, ask.usage)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{stale, Stale};
    use crate::domain::library::fingerprint::fingerprint;
    use crate::application::ports::Showcase;
    use crate::testing::ports::{GivenShowcase, MemoryCanvas};
    use serde_json::json;
    use std::path::Path;

    fn layer(fill: &str) -> serde_json::Value {
        json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 24, "height": 24, "fill": { "hex": fill, "alpha": 1 } })
    }

    #[test]
    fn given_a_record_of_two_states_when_one_renders_differently_and_a_third_is_new_then_the_canvas_is_behind_on_those_and_the_written_record_catches_up() {
        // Given a canvas drawn from a card's default and pressed states, and a pill no longer shown
        let before = GivenShowcase { captures: vec![("card", "default", layer("#111111")), ("card", "pressed", layer("#222222"))], ..GivenShowcase::default() };
        let drawn = before.captured(Path::new("")).map_err(|f| f.error).unwrap();
        let print = |state: &str| json!(drawn.iter().find(|s| s.state == state).map(|s| fingerprint(s, "orca")));
        let canvas = MemoryCanvas::recorded(json!({ "threshold": 0.01, "skins": { "orca": { "card.default": print("default"), "card.pressed": print("pressed"), "pill.default": "0000000000000000" } } }));
        // And a showcase whose pressed card changed colour and which shows a disabled card since
        let now = GivenShowcase { captures: vec![("card", "default", layer("#111111")), ("card", "pressed", layer("#333333")), ("card", "disabled", layer("#444444"))], ..GivenShowcase::default() };
        let ask = |write: bool| Stale { layers: Some(Path::new("captures")), export: None, skin: Some("orca"), sources: false, write, keep: None, usage: "usage" };

        // When the canvas is asked what it is behind on
        let report = stale(&canvas, &now, &ask(false)).map_err(|f| f.error).unwrap();

        // Then it names the changed, the new and the gone state, and leaves the record as it was
        assert_eq!((&report["stale"], &report["new"], &report["gone"]), (&json!(["card.pressed"]), &json!(["card.disabled"]), &json!(["pill.default"])));
        assert_eq!((&report["written"], &canvas.stored.borrow()["skins"]["orca"]["pill.default"]), (&json!(false), &json!("0000000000000000")));

        // When the record is written, then asked again
        stale(&canvas, &now, &ask(true)).map_err(|f| f.error).unwrap();
        let after = stale(&canvas, &now, &ask(false)).map_err(|f| f.error).unwrap();

        // Then the canvas is behind on nothing, and no program was handed to it
        assert_eq!((&after["stale"], &after["new"], &after["gone"]), (&json!([]), &json!([]), &json!([])));
        assert!(canvas.handed.borrow().is_empty());
    }
}
