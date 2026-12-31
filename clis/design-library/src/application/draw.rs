//! Drawing on the canvas: the library's component sets, the sheet a fidelity check is pictured from, the reader of a page
//! of screens, and the app's tokens as variables. Each ends as programs handed to the canvas.
use super::ports::{Canvas, Plan, Showcase};
use super::{failed, Failure};
use crate::domain::library::fingerprint::{fingerprint, hashed};
use crate::domain::library::structure::{cells, plan};
use crate::domain::library::tree::{arranging, drawn, drawn_placed, pairs, tiles, Arranged, State};
use serde_json::{json, Value};
use std::path::Path;

const SHEET_PAGE: &str = "Fidelity sheet (generated)";
const A_FILE: &str = "give --out a file that can be written";

pub struct Library<'a> {
    pub layers: &'a Path,
    /// The same states captured in the light appearance.
    pub light: Option<&'a Path>,
    pub bind: bool,
    pub arrange: bool,
    pub skin: &'a str,
    pub page: &'a str,
    pub font: Option<&'a str>,
    pub out: &'a Path,
    /// The longest a program may be, when not the canvas's own limit.
    pub most: Option<usize>,
    pub usage: &'static str,
}

/// The first text of a layer tree, as the font family the page set it in.
fn text_family(layer: &Value) -> Option<&str> {
    layer["font"]["family"].as_str().or_else(|| layer["children"].as_array()?.iter().find_map(text_family))
}

/// The canvas font for what the captures were set in: the system font is SF Pro there, and no text at all is Inter.
fn family(all: &[State]) -> String {
    match all.iter().find_map(|state| text_family(&state.capture["root"])) {
        Some("-apple-system" | "system-ui" | "BlinkMacSystemFont") => "SF Pro".into(),
        Some(named) => named.into(),
        None => "Inter".into(),
    }
}

fn key(state: &State) -> String {
    format!("{}.{}", state.item, state.state)
}

pub fn library(canvas: &dyn Canvas, showcase: &dyn Showcase, ask: &Library) -> Result<Value, Failure> {
    let (usage, skin, page) = (ask.usage, ask.skin, ask.page);
    let all = showcase.captured(ask.layers)?;
    let mut both = match ask.light {
        Some(dir) => Some(pairs(&all, showcase.captured(dir)?).map_err(|e| failed(e, "capture both appearances from one export: wf design capture --scheme dark, then --scheme light"))?),
        None if ask.bind => return Err(failed("--bind wants --light <dir>: it binds paints to the pairs of both appearances", usage)),
        None => None,
    };
    if let (Some(both), true) = (both.as_mut(), ask.bind) {
        let recorded = canvas.record(usage)?.stored;
        let drawn = |s: &&State| recorded["skins"][skin][key(s)] == json!(fingerprint(s, skin));
        both.bound = all.iter().filter(drawn).map(key).collect();
    }
    let arranged: Arranged = match (ask.arrange, ask.bind) {
        (true, true) => return Err(failed("--arrange and --bind are two runs: one switches auto-layout on, the other binds paints", usage)),
        (true, false) => {
            let recorded = canvas.record(usage)?.stored;
            // Held as captured: drawn from this capture, with its layouts or before layouts were carried.
            let held = |s: &&State| [drawn(s, skin), drawn_placed(s, skin)].iter().any(|text| recorded["skins"][skin][key(s)] == json!(hashed(text)));
            all.iter().filter(held).map(key).collect()
        }
        (false, _) => Arranged::new(),
    };
    let font = ask.font.map_or_else(|| family(&all), str::to_string);
    let dpr = all.first().and_then(|state| state.capture["screen"]["dpr"].as_f64()).unwrap_or(1.0);
    let most = ask.most.unwrap_or_else(|| canvas.longest());
    let bare = canvas.program(&Plan::Library(&json!({ "page": page, "font": font, "skin": skin, "dpr": dpr })))?;
    let room = most.checked_sub(bare.len()).ok_or_else(|| failed(format!("--max-chars {most} is less than the builder itself"), usage))?;
    let parts = arranging(&all, skin, room, both.as_ref(), &arranged).map_err(|e| failed(e, "raise --max-chars, or capture fewer states of that item"))?;
    let (mut scripts, mut skipped, mut colours) = (Vec::new(), Vec::new(), std::collections::BTreeSet::new());
    for (i, part) in parts.into_iter().enumerate() {
        let mut data = part.data;
        colours.extend(data["colours"].as_array().into_iter().flatten().filter_map(|pair| pair[0].as_str().map(str::to_string)));
        data["page"] = json!(page);
        data["font"] = json!(font);
        data["skin"] = json!(skin);
        data["dpr"] = json!(dpr);
        let text = canvas.program(&Plan::Library(&data))?;
        let path = ask.out.join(format!("{skin}-{:02}.js", i + 1));
        canvas.hand_over(&text, &path, "give --out a directory that can be written")?;
        scripts.push(json!({ "path": path, "chars": text.chars().count(), "sets": part.sets }));
        skipped.extend(part.skipped);
    }
    let mut result = json!({ "scripts": scripts, "states": all.len(), "skin": skin, "page": page, "font": font, "skipped": skipped });
    if ask.arrange {
        result["arranged"] = json!(all.iter().map(key).filter(|key| arranged.contains(key)).collect::<Vec<_>>());
    }
    if let Some(both) = both {
        result["colours"] = json!(colours);
        result["bound"] = json!(all.iter().map(key).filter(|key| both.bound.contains(key)).collect::<Vec<_>>());
    }
    Ok(result)
}

/// `scheme` is `Light` or `Dark` when the sheet shows one appearance of states bound to both.
pub fn sheet(canvas: &dyn Canvas, showcase: &dyn Showcase, layers: &Path, skin: &str, page: &str, scheme: Option<&str>, out: &Path) -> Result<Value, Failure> {
    let all = showcase.captured(layers)?;
    let scale = all[0].capture["screen"]["dpr"].as_f64().unwrap_or(1.0);
    let text = canvas.program(&Plan::Sheet(&json!({ "page": page, "sheet": SHEET_PAGE, "scale": scale, "scheme": scheme, "tiles": tiles(&all, skin) })))?;
    canvas.hand_over(&text, out, A_FILE)?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "states": all.len(), "skin": skin, "page": page, "sheet": SHEET_PAGE, "scale": scale, "scheme": scheme }))
}

/// The library file's pages for the states captured in `layers`: `skins` in the order of their columns, `page` the one
/// that holds the component sets. With `check` the program only reads the file back.
pub fn structure(canvas: &dyn Canvas, showcase: &dyn Showcase, layers: &Path, skins: &[&str], page: &str, check: bool, out: &Path) -> Result<Value, Failure> {
    let mut planned = plan(&showcase.captured(layers)?, skins, page);
    let pages: Vec<Value> = planned["pages"].as_array().into_iter().flatten().map(|one| one["name"].clone()).collect();
    let (components, cells) = (planned["items"].as_array().map_or(0, Vec::len), cells(&planned));
    planned["check"] = json!(check);
    let text = canvas.program(&Plan::Structure(&planned))?;
    canvas.hand_over(&text, out, A_FILE)?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "pages": pages, "components": components, "cells": cells, "check": check }))
}

pub fn screens(canvas: &dyn Canvas, name: &str, page: &str, out: &Path) -> Result<Value, Failure> {
    let text = canvas.program(&Plan::Screens(&json!({ "page": page, "name": name })))?;
    canvas.hand_over(&text, out, A_FILE)?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "page": page, "name": name }))
}

pub fn tokens(canvas: &dyn Canvas, showcase: &dyn Showcase, page: &str, out: &Path) -> Result<Value, Failure> {
    let tokens = showcase.tokens()?;
    let groups = tokens.data();
    let text = canvas.program(&Plan::Tokens(&json!({ "page": page, "groups": groups })))?;
    canvas.hand_over(&text, out, A_FILE)?;
    let collections: Vec<Value> = groups.as_array().into_iter().flatten().map(|group| json!({ "collection": group["collection"], "variables": group["tokens"].as_array().map_or(0, Vec::len) })).collect();
    Ok(json!({ "script": out, "chars": text.chars().count(), "page": page, "tokens": tokens.count(), "collections": collections }))
}

#[cfg(test)]
mod tests {
    use super::tokens;
    use crate::testing::ports::{GivenShowcase, MemoryCanvas};
    use serde_json::{json, Value};
    use std::path::Path;

    #[test]
    fn given_the_apps_tokens_when_they_are_drawn_then_the_canvas_is_handed_one_program_that_holds_each_collection_for_the_page() {
        // Given a token source of two spaces, one font size and one radius
        let showcase = GivenShowcase { tokens: "export const tokens = {\n  space: {\n    2: 8,\n    4: 16,\n  } as const,\n  size: {\n    sm: 13,\n  } as const,\n  radius: {\n    lg: 12,\n  } as const,\n} as const;\n", ..GivenShowcase::default() };
        let canvas = MemoryCanvas::recorded(json!({}));

        // When the tokens are drawn for a page
        let result = tokens(&canvas, &showcase, "Tokens", Path::new("out/tokens.js")).map_err(|f| f.error).unwrap();

        // Then one program went to the place asked, planned for that page with every token
        let handed = canvas.handed.borrow();
        let program: Value = serde_json::from_str(&handed[0].1).unwrap();
        assert_eq!((handed.len(), handed[0].0.as_path(), &program["plan"], &program["data"]["page"]), (1, Path::new("out/tokens.js"), &json!("tokens"), &json!("Tokens")));
        assert_eq!((&result["tokens"], &result["page"]), (&json!(4), &json!("Tokens")));
    }
}
