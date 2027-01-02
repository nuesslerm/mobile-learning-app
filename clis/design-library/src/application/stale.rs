//! Whether the canvas was drawn from what the app renders now: each skin's states against the record of what was drawn,
//! and the showcase's sources against the hash they had then.
use super::ports::Showcase;
use super::{failed, Design, Failure};
use crate::domain::library::fingerprint::{fingerprint, APPEARANCES};
use crate::domain::library::tree::State;
use serde_json::{json, Map, Value};
use std::path::Path;
use use_case::blocking::{Handler, Message};

pub struct FindStale<'a> {
    pub layers: Option<&'a Path>,
    pub export: Option<&'a str>,
    pub skin: Option<&'a str>,
    /// `light` or `dark`: the appearance the layers show, or the one appearance to capture from an export.
    pub scheme: Option<&'a str>,
    pub sources: bool,
    pub write: bool,
    /// Where the captures of an export are kept, when they are.
    pub keep: Option<&'a Path>,
    pub usage: &'static str,
}

/// One skin's captures in one appearance against its record: which states differ, are not recorded, or are recorded and
/// no longer captured.
fn behind(stored: &mut Value, (scheme, key): (&str, &str), skin: &str, all: &[State], write: bool) -> Value {
    let now: Map<String, Value> = all.iter().map(|s| (format!("{}.{}", s.item, s.state), json!(fingerprint(s, skin)))).collect();
    let before = stored[key][skin].as_object().cloned().unwrap_or_default();
    let changed: Vec<&String> = now.iter().filter(|(name, print)| before.get(*name).is_some_and(|old| old != *print)).map(|(name, _)| name).collect();
    let new: Vec<&String> = now.keys().filter(|name| !before.contains_key(*name)).collect();
    let gone: Vec<&String> = before.keys().filter(|name| !now.contains_key(*name)).collect();
    let result = json!({ "skin": skin, "scheme": scheme, "states": all.len(), "stale": changed, "new": new, "gone": gone });
    if write {
        stored[key][skin] = Value::Object(now);
    }
    result
}

/// The appearances asked for, each with its key in the record: the one named, or both.
fn appearances(scheme: Option<&str>, usage: &'static str) -> Result<Vec<(&'static str, &'static str)>, Failure> {
    let wanted: Vec<_> = APPEARANCES.into_iter().filter(|(one, _)| scheme.is_none_or(|asked| asked == *one)).collect();
    if wanted.is_empty() {
        return Err(failed("--scheme wants light or dark", usage));
    }
    Ok(wanted)
}

/// Every recorded skin, or the one named, captured from the export in each appearance and compared with its record.
fn behind_in_export(showcase: &dyn Showcase, stored: &mut Value, export: &str, ask: &FindStale) -> Result<Value, Failure> {
    let recorded = || stored["skins"].as_object().map(|skins| skins.keys().cloned().collect()).unwrap_or_default();
    let skins: Vec<String> = ask.skin.map_or_else(recorded, |one| vec![one.to_string()]);
    if skins.is_empty() {
        return Err(failed("the record names no skin", "name the skin to capture with --skin <id>"));
    }
    let mut compared = Vec::new();
    for appearance in appearances(ask.scheme, ask.usage)? {
        let captured = showcase.capture_skins(export, &skins, appearance.0, ask.keep)?;
        compared.extend(skins.iter().zip(&captured).map(|(skin, all)| behind(stored, appearance, skin, all, ask.write)));
    }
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

impl Message for FindStale<'_> {
    type Output = Value;
    type Error = Failure;
}

impl Handler<FindStale<'_>> for Design {
    fn handle(&mut self, ask: FindStale<'_>) -> Result<Value, Failure> {
        let mut record = self.canvas.record(ask.usage)?;
        let write = ask.write;
        let mut result = match (ask.layers, ask.export, ask.skin) {
            (None, None, None) if ask.sources && !write => json!({}),
            (Some(layers), None, Some(skin)) => {
                let shown = appearances(Some(ask.scheme.unwrap_or("dark")), ask.usage)?[0];
                behind(&mut record.stored, shown, skin, &self.showcase.captured(layers)?, write)
            }
            (None, Some(export), _) => behind_in_export(&*self.showcase, &mut record.stored, export, &ask)?,
            _ => return Err(failed("want --export <dir>, --layers <dir> with --skin <id>, or --sources alone", ask.usage)),
        };
        match sources(&*self.showcase, &record.stored)? {
            Some(report) => {
                // Only a record of every skin in both appearances speaks for the sources as a whole.
                if write && ask.export.is_some() && ask.skin.is_none() && ask.scheme.is_none() {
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
            self.canvas.keep(&record, ask.usage)?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::FindStale;
    use crate::application::ports::Showcase;
    use crate::domain::library::fingerprint::fingerprint;
    use crate::testing::ports::{design, GivenShowcase, MemoryCanvas};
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
        let ask = |write: bool| FindStale { layers: Some(Path::new("captures")), export: None, skin: Some("orca"), scheme: None, sources: false, write, keep: None, usage: "usage" };

        // When the canvas is asked what it is behind on
        let report = design(&canvas, &now).run(ask(false)).map_err(|f| f.error).unwrap();

        // Then it names the changed, the new and the gone state, and leaves the record as it was
        assert_eq!((&report["stale"], &report["new"], &report["gone"]), (&json!(["card.pressed"]), &json!(["card.disabled"]), &json!(["pill.default"])));
        assert_eq!((&report["written"], &canvas.stored.borrow()["skins"]["orca"]["pill.default"]), (&json!(false), &json!("0000000000000000")));

        // When the record is written, then asked again
        design(&canvas, &now).run(ask(true)).map_err(|f| f.error).unwrap();
        let after = design(&canvas, &now).run(ask(false)).map_err(|f| f.error).unwrap();

        // Then the canvas is behind on nothing, and no program was handed to it
        assert_eq!((&after["stale"], &after["new"], &after["gone"]), (&json!([]), &json!([]), &json!([])));
        assert!(canvas.handed.borrow().is_empty());
    }

    #[test]
    fn given_a_library_recorded_in_both_appearances_when_a_state_changes_in_light_alone_then_only_its_light_record_is_behind() {
        // Given a card drawn in both appearances of a skin and recorded so
        let drawn = GivenShowcase { captures: vec![("card", "default", layer("#111111"))], light: vec![("card", "default", layer("#eeeeee"))], ..GivenShowcase::default() };
        let canvas = MemoryCanvas::recorded(json!({ "threshold": 0.01, "skins": { "orca": {} } }));
        let ask = |scheme: Option<&'static str>, write: bool| FindStale { layers: None, export: Some("dist"), skin: None, scheme, sources: false, write, keep: None, usage: "usage" };
        let first = design(&canvas, &drawn).run(ask(None, true)).map_err(|f| f.error).unwrap();

        // When its light drawing alone changes
        let now = GivenShowcase { captures: vec![("card", "default", layer("#111111"))], light: vec![("card", "default", layer("#dddddd"))], ..GivenShowcase::default() };
        let report = design(&canvas, &now).run(ask(None, false)).map_err(|f| f.error).unwrap();
        let dark_alone = design(&canvas, &now).run(ask(Some("dark"), false)).map_err(|f| f.error).unwrap();

        // Then the first record takes the card as new in each appearance, and the change is named under light only
        assert_eq!((&first["behind"], &first["skins"][0]["new"], &first["skins"][1]["new"]), (&json!(2), &json!(["card.default"]), &json!(["card.default"])));
        let found = |at: usize| (report["skins"][at]["scheme"].clone(), report["skins"][at]["stale"].clone());
        assert_eq!((&report["behind"], found(0), found(1)), (&json!(1), (json!("dark"), json!([])), (json!("light"), json!(["card.default"]))), "{report}");
        // and a look at dark alone finds nothing
        assert_eq!((&dark_alone["behind"], dark_alone["skins"].as_array().map(Vec::len)), (&json!(0), Some(1)), "{dark_alone}");
    }
}
