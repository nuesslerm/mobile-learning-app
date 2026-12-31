//! `wf design sheet` and `wf design fidelity`: the pixel check of the Figma library against the web render. `sheet` writes
//! the script that lays one skin's drawn states out for a single screenshot; `fidelity` compares that screenshot, state
//! by state, with the screen shots taken beside the captures. Text is judged by its box: each text is painted over as a
//! block of its own colour on both sides, since two renderers never draw the same glyphs alike.
use crate::infrastructure::figma::{failed, record, runnable, states, Failure};
use crate::domain::library::tree::tiles;
use harness_core::golden::{self, Image, Tolerance};
use serde_json::{json, Value};
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

const SHEET: &str = include_str!("../figma/sheet.mts");
const SHEET_PAGE: &str = "Fidelity sheet (generated)";
pub(crate) const SHEET_SPEC: Spec = Spec { values: &["layers", "skin", "out", "page", "scheme"], positional: Positional::None, ..Spec::NONE };
pub(crate) const FIDELITY_SPEC: Spec = Spec { values: &["layers", "sheet", "boxes", "fingerprints", "out"], positional: Positional::None, ..Spec::NONE };

pub(crate) fn sheet(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf design sheet --layers <dir> --skin <id> --out <file> [--scheme light|dark]";
    let (Some(layers), Some(skin), Some(out)) = (p.val("layers"), p.val("skin"), p.val("out")) else {
        return Err(failed("want --layers <dir>, --skin <id> and --out <file>", usage));
    };
    let page = p.val("page").unwrap_or("Library (generated)");
    let all = states(Path::new(layers))?;
    let scale = all[0].capture["screen"]["dpr"].as_f64().unwrap_or(1.0);
    let scheme = match p.val("scheme") {
        Some("light") => Some("Light"),
        Some("dark") => Some("Dark"),
        Some(_) => return Err(failed("--scheme wants light or dark", usage)),
        None => None,
    };
    let data = json!({ "page": page, "sheet": SHEET_PAGE, "scale": scale, "scheme": scheme, "tiles": tiles(&all, skin) });
    let text = format!("{}\nreturn await buildSheet({data});\n", runnable(SHEET)?);
    let write = Path::new(out).parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(out, &text));
    write.map_err(|e| failed(format!("cannot write {out}: {e}"), "give --out a file that can be written"))?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "states": all.len(), "skin": skin, "page": page, "sheet": SHEET_PAGE, "scale": scale, "scheme": scheme }))
}

pub(crate) fn picture(path: &Path, next: &'static str) -> Result<Image, Failure> {
    let bytes = std::fs::read(path).map_err(|e| failed(format!("cannot read {}: {e}", path.display()), next))?;
    golden::decode(&bytes).map_err(|e| failed(format!("{} is not a PNG: {e}", path.display()), next))
}

/// Four JSON numbers, or nothing when one of them is not a number.
fn numbers(of: [&Value; 4]) -> Option<[f64; 4]> {
    Some([of[0].as_f64()?, of[1].as_f64()?, of[2].as_f64()?, of[3].as_f64()?])
}

/// A box of four numbers as whole pixels at a scale, or nothing when one of them is not a number.
fn pixels(of: [&Value; 4], scale: f64) -> Option<[usize; 4]> {
    numbers(of).map(|all| all.map(|value| (value * scale).round().max(0.0) as usize))
}

/// The part of an image a box covers, clipped to the image.
fn crop(image: &Image, [x, y, width, height]: [usize; 4]) -> Image {
    let (x, y) = (x.min(image.width), y.min(image.height));
    let (width, height) = (width.min(image.width - x), height.min(image.height - y));
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in y..y + height {
        let start = (row * image.width + x) * 4;
        rgba.extend_from_slice(&image.rgba[start..start + width * 4]);
    }
    Image { width, height, rgba }
}

/// A text's box and colour, in pixels of the picture it is in.
type Block = ([usize; 4], [u8; 3]);

/// `#f5f5f7` as its three bytes; black when it is not a colour.
fn rgb(hex: &Value) -> [u8; 3] {
    let digits = hex.as_str().unwrap_or_default().trim_start_matches('#');
    let part = |at: usize| digits.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok()).unwrap_or(0);
    [part(0), part(2), part(4)]
}

/// A box from its left, top, width and height at a scale, each edge on the nearest pixel so neighbours still meet.
fn block([x, y, width, height]: [f64; 4], scale: f64, colour: [u8; 3]) -> Block {
    let edge = |v: f64| (v * scale).round().max(0.0) as usize;
    ([edge(x), edge(y), edge(x + width) - edge(x), edge(y + height) - edge(y)], colour)
}

/// Every text of a captured tree as a block, in device pixels from the element's corner. Figma keeps a text's box on
/// whole points, so the web's box grows to whole points the same way before it is scaled.
fn web_blocks(layer: &Value, dpr: f64, into: &mut Vec<Block>) {
    if layer["type"] == "text" {
        let whole = |side: f64| (side - 0.01).ceil();
        let at = numbers([&layer["x"], &layer["y"], &layer["width"], &layer["height"]]);
        into.extend(at.map(|[x, y, width, height]| block([x, y, whole(width), whole(height)], dpr, rgb(&layer["fill"]["hex"]))));
    }
    for child in layer["children"].as_array().into_iter().flatten() {
        web_blocks(child, dpr, into);
    }
}

/// The picture with each block painted over it, clipped to the picture.
fn blocked(image: &Image, blocks: &[Block]) -> Image {
    let mut out = image.clone();
    for &([x, y, width, height], [r, g, b]) in blocks {
        for row in y.min(out.height)..(y + height).min(out.height) {
            for column in x.min(out.width)..(x + width).min(out.width) {
                let at = (row * out.width + column) * 4;
                out.rgba[at..at + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    out
}

/// How many pixels differ between two pictures, and the canvas they were compared on.
pub(crate) fn differing(figma: &Image, web: &Image) -> (usize, usize, usize) {
    let (mask, width, height) = golden::compare(figma, web, &Tolerance::default());
    (mask.iter().filter(|differs| **differs).count(), width, height)
}

fn keep(image: &Image, path: &Path) -> Result<(), Failure> {
    let write = golden::encode(image).and_then(|bytes| std::fs::write(path, bytes).map_err(|e| e.to_string()));
    write.map_err(|e| failed(format!("cannot write {}: {e}", path.display()), "give --out a directory that can be written"))
}

pub(crate) fn fidelity(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf design fidelity --layers <dir> --sheet <png> --boxes <file>";
    let (Some(layers), Some(sheet), Some(boxes)) = (p.val("layers"), p.val("sheet"), p.val("boxes")) else {
        return Err(failed("want --layers <dir>, --sheet <png> and --boxes <file>", usage));
    };
    let threshold = record(p, usage)?.1["threshold"].as_f64().unwrap_or(0.01);
    let all = states(Path::new(layers))?;
    let sheet = picture(Path::new(sheet), "screenshot the sheet again, at its full size")?;
    let answer = std::fs::read_to_string(boxes).map_err(|e| failed(format!("cannot read {boxes}: {e}"), usage))?;
    let answer: Value = serde_json::from_str(&answer).map_err(|e| failed(format!("{boxes} is not JSON: {e}"), "save what the sheet script answered, as it is"))?;
    if let Some(out) = p.val("out") {
        std::fs::create_dir_all(out).map_err(|e| failed(format!("cannot create {out}: {e}"), "give --out a directory that can be written"))?;
    }
    let (mut rows, mut over, mut missing) = (Vec::new(), Vec::new(), Vec::new());
    for s in &all {
        let name = format!("{}.{}", s.item, s.state);
        let (origin, root, dpr) = (&s.capture["origin"], &s.capture["root"], s.capture["screen"]["dpr"].as_f64().unwrap_or(1.0));
        let Some(on_screen) = pixels([&origin["x"], &origin["y"], &root["width"], &root["height"]], dpr) else {
            return Err(failed(format!("the capture of {name} does not say where the element stood"), "capture it again: wf browser layers records the origin"));
        };
        let shot = Path::new(layers).join(format!("{name}.png"));
        let tile = &answer["boxes"][&name];
        let (Some(on_sheet), true) = (pixels([&tile[0], &tile[1], &tile[2], &tile[3]], 1.0), shot.is_file()) else {
            missing.push(name);
            continue;
        };
        let web = crop(&picture(&shot, "take the screen shot again: wf browser take-screenshot")?, on_screen);
        let figma = crop(&sheet, on_sheet);
        let mut on_web = Vec::new();
        web_blocks(root, dpr, &mut on_web);
        let drawn = answer["texts"][&name].as_array().into_iter().flatten();
        let on_figma: Vec<Block> = drawn.filter_map(|text| Some(block(numbers([&text[0], &text[1], &text[2], &text[3]])?, 1.0, rgb(&text[4])))).collect();
        let (glyphs, ..) = differing(&figma, &web);
        let judged = (blocked(&web, &on_web), blocked(&figma, &on_figma));
        let (changed, width, height) = differing(&judged.1, &judged.0);
        let share = |count: usize| ((count as f64 / (width * height).max(1) as f64) * 10_000.0).round() / 10_000.0;
        if let Some(out) = p.val("out") {
            for (image, kind) in [(&judged.0, "web"), (&judged.1, "figma"), (&web, "web.drawn"), (&figma, "figma.drawn")] {
                keep(image, &Path::new(out).join(format!("{name}.{kind}.png")))?;
            }
        }
        if share(changed) > threshold {
            over.push(name.clone());
        }
        rows.push(json!({ "state": name, "width": width, "height": height, "texts": on_web.len(), "changed": changed, "share": share(changed), "glyphs": share(glyphs) }));
    }
    let pass = over.is_empty() && missing.is_empty();
    Ok(json!({ "threshold": threshold, "states": rows, "failed": over, "missing": missing, "pass": pass }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wf_kit::args::parse_spec;

    fn args(of: &[&str]) -> Vec<String> {
        of.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn given_a_drawn_library_when_the_sheet_script_runs_twice_then_one_sheet_holds_each_drawn_state_at_the_render_scale() {
        // Given two states of one item drawn on a canvas at 24 by 24 with a label in it, captured at three device pixels a point
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-sheet-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "origin": { "x": 24, "y": 24 }, "backdrop": { "hex": "#0a0a0b", "alpha": 1 },
            "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 24, "height": 24, "children": [
                { "type": "text", "name": "Go", "x": 2, "y": 4, "width": 16, "height": 16, "characters": "Go", "lines": 1, "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 16, "weight": 400 } }] } });
        for state in ["default", "filled"] {
            std::fs::write(layers.join(format!("icon.{state}.json")), capture.to_string()).unwrap();
        }
        let at = |path: &Path| path.to_str().unwrap().to_string();
        let drawing = args(&["--layers", &at(&layers), "--skin", "orca", "--out", &at(&out)]);
        crate::infrastructure::figma::script(&parse_spec(&drawing, &crate::infrastructure::figma::SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(out.join("orca-01.js")).unwrap();

        // And a third state captured since, which Figma does not hold yet
        std::fs::write(layers.join("icon.pressed.json"), capture.to_string()).unwrap();

        // When the sheet script is written and run twice
        let script = out.join("sheet.js");
        let answer = sheet(&parse_spec(&args(&["--layers", &at(&layers), "--skin", "orca", "--out", &at(&script)]), &SHEET_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let lay = std::fs::read_to_string(&script).unwrap();
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\nawait (async () => {{ {draw} }})();\nconst lay = async () => {{ {lay} }};\nconst first = await lay(); const second = await lay();\nconsole.log(JSON.stringify([first, second, canvas.pages()]));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let ran = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((ran.code, ran.timed_out), (0, false), "{}", ran.stderr);
        let ran: Value = serde_json::from_str(&ran.stdout).unwrap();

        // Then the script is for the captures' scale, and each drawn state has a box of whole pixels at that scale
        assert_eq!((&answer["scale"], &answer["states"]), (&json!(3.0), &json!(3)));
        assert_eq!(ran[1]["boxes"], json!({ "icon.default": [0, 0, 72, 72], "icon.filled": [88, 0, 72, 72] }));
        assert_eq!((&ran[1]["width"], &ran[1]["height"], &ran[1]["missing"]), (&json!(160), &json!(72), &json!(["icon.pressed"])));

        // And each text of a state is told by its box in the tile and its colour, so the check can judge it as a block
        assert_eq!(ran[1]["texts"], json!({ "icon.default": [[6, 12, 48, 48, "#f5f5f7"]], "icon.filled": [[6, 12, 48, 48, "#f5f5f7"]] }));

        // And the second run replaced the first sheet: the library page and one sheet page, each tile a detached copy on its backdrop
        let pages = ran[2].as_array().unwrap();
        let names: Vec<&str> = pages.iter().map(|page| page["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Library (generated)", "Fidelity sheet (generated)"]);
        let tile = &pages[1]["children"][0]["children"][1];
        assert_eq!((&tile["name"], &tile["x"], &tile["clipsContent"]), (&json!("icon.filled"), &json!(88), &json!(true)));
        assert_eq!(tile["fills"][0]["color"], json!({ "r": 10.0 / 255.0, "g": 10.0 / 255.0, "b": 11.0 / 255.0 }));
        assert_eq!((&tile["children"][0]["type"], &tile["children"][0]["width"]), (&json!("FRAME"), &json!(72)));
    }

    #[test]
    fn given_a_library_drawn_from_both_appearances_when_the_light_sheet_runs_then_the_sheet_stands_in_the_light_mode() {
        // Given one state captured dark and light, and a library drawn from both and one drawn from the dark capture alone
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-sheet-scheme-{}", std::process::id()));
        let at = |path: &Path| path.to_str().unwrap().to_string();
        let captured = |scheme: &str, fill: &str| {
            let layers = dir.join(scheme);
            std::fs::create_dir_all(&layers).unwrap();
            let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 24, "height": 24, "fill": { "hex": fill, "alpha": 1 } } });
            std::fs::write(layers.join("icon.default.json"), capture.to_string()).unwrap();
            layers
        };
        let (dark, light) = (captured("dark", "#1c1c1e"), captured("light", "#fafafa"));
        let drawn = |name: &str, more: &[&str]| {
            let out = dir.join(name);
            let asked = args(&[&["--layers", &at(&dark), "--skin", "orca", "--out", &at(&out)], more].concat());
            crate::infrastructure::figma::script(&parse_spec(&asked, &crate::infrastructure::figma::SPEC).unwrap()).map_err(|f| f.error).unwrap();
            std::fs::read_to_string(out.join("orca-01.js")).unwrap()
        };
        let (both, dark_only) = (drawn("both", &["--light", &at(&light)]), drawn("dark-only", &[]));

        // When the sheet script for the light appearance runs on each
        let script = dir.join("sheet.js");
        let answer = sheet(&parse_spec(&args(&["--layers", &at(&light), "--skin", "orca", "--scheme", "light", "--out", &at(&script)]), &SHEET_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let lay = std::fs::read_to_string(&script).unwrap();
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let run = |name: &str, draw: &str| {
            let program = dir.join(format!("{name}.mjs"));
            std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\nawait (async () => {{ {draw} }})();\nawait (async () => {{ {lay} }})();\nconsole.log(JSON.stringify(canvas.pages()));")).unwrap();
            wf_kit::proc::capture(&std::env::var("WF_NODE").unwrap_or_else(|_| "node".into()), &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)))
        };
        let (stood, refused) = (run("both", &both), run("dark-only", &dark_only));
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the sheet of the library with both stands in the Light mode of the Scheme collection, its second
        assert_eq!((&answer["scheme"], stood.code), (&json!("Light"), 0), "{}", stood.stderr);
        let pages: Value = serde_json::from_str(&stood.stdout).unwrap();
        assert_eq!(pages[1]["children"][0]["explicitVariableModes"], json!({ "VariableCollectionId:1": "1:1" }));

        // And on the library that holds no light colours the script fails and says what to draw first
        assert_ne!(refused.code, 0);
        assert!(refused.stderr.contains("the file has no Light mode in a Scheme collection"), "{}", refused.stderr);
    }

    fn filled(width: usize, height: usize, colour: [u8; 4]) -> Image {
        Image { width, height, rgba: colour.repeat(width * height) }
    }

    fn paint(image: &mut Image, [x, y, width, height]: [usize; 4], colour: [u8; 4]) {
        for row in y..y + height {
            for column in x..x + width {
                let at = (row * image.width + column) * 4;
                image.rgba[at..at + 4].copy_from_slice(&colour);
            }
        }
    }

    #[test]
    fn given_a_sheet_and_screen_shots_when_fidelity_runs_then_each_state_gets_its_changed_share_and_the_ones_over_the_threshold_fail() {
        // Given states captured at two device pixels a point, the element 4 by 3 at (2, 1): red on a dark screen
        let dir = std::env::temp_dir().join(format!("wf-design-fidelity-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let (dark, red, blue, white) = ([10, 10, 11, 255], [255, 0, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255]);
        let capture = |children: Value| json!({ "screen": { "width": 10, "height": 6, "dpr": 2 }, "origin": { "x": 2, "y": 1 }, "backdrop": null,
            "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 4, "height": 3, "children": children } });
        let mut screen = filled(20, 12, dark);
        paint(&mut screen, [4, 2, 8, 6], red);
        for state in ["same", "off", "unshot"] {
            std::fs::write(layers.join(format!("pill.{state}.json")), capture(json!([])).to_string()).unwrap();
            if state != "unshot" {
                std::fs::write(layers.join(format!("pill.{state}.png")), golden::encode(&screen).unwrap()).unwrap();
            }
        }

        // And two states with a white label at (1, 1) in the element, its glyphs drawn in the left half of its box, which
        // is 1.6 by 0.7 in the web render and so 2 by 1 once on whole points
        let label = json!([{ "type": "text", "name": "Go", "x": 1, "y": 1, "width": 1.6, "height": 0.7, "characters": "Go", "fill": { "hex": "#ffffff", "alpha": 1 } }]);
        paint(&mut screen, [6, 4, 2, 2], white);
        for state in ["glyphs", "moved"] {
            std::fs::write(layers.join(format!("pill.{state}.json")), capture(label.clone()).to_string()).unwrap();
            std::fs::write(layers.join(format!("pill.{state}.png")), golden::encode(&screen).unwrap()).unwrap();
        }

        // And a sheet: the red box, the label with other glyphs in the same box, the label two pixels to the right, a half-blue box
        let mut tiles = filled(40, 6, dark);
        for x in [0, 8, 16, 24] {
            paint(&mut tiles, [x, 0, 8, 6], red);
        }
        paint(&mut tiles, [12, 2, 2, 2], white);
        paint(&mut tiles, [20, 2, 2, 2], white);
        paint(&mut tiles, [28, 0, 4, 6], blue);
        let (sheet, boxes) = (dir.join("sheet.png"), dir.join("boxes.json"));
        std::fs::write(&sheet, golden::encode(&tiles).unwrap()).unwrap();
        std::fs::write(&boxes, json!({
            "boxes": { "pill.same": [0, 0, 8, 6], "pill.glyphs": [8, 0, 8, 6], "pill.moved": [16, 0, 8, 6], "pill.off": [24, 0, 8, 6], "pill.unshot": [0, 0, 8, 6] },
            "texts": { "pill.glyphs": [[2, 2, 4, 2, "#ffffff"]], "pill.moved": [[4, 2, 4, 2, "#ffffff"]] } }).to_string()).unwrap();

        // When fidelity runs with no record, so at the default threshold of one pixel in a hundred
        let at = |path: &Path| path.to_str().unwrap().to_string();
        let call = args(&["--layers", &at(&layers), "--sheet", &at(&sheet), "--boxes", &at(&boxes), "--fingerprints", &at(&dir.join("none.json")), "--out", &at(&dir.join("crops"))]);
        let answer = fidelity(&parse_spec(&call, &FIDELITY_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let kept = ["web", "figma", "web.drawn", "figma.drawn"].iter().all(|kind| dir.join(format!("crops/pill.off.{kind}.png")).is_file());
        std::fs::remove_dir_all(&dir).unwrap();

        // Then a label counts by its box, not its glyphs: other glyphs in the same box change nothing, a moved box does
        assert_eq!(answer["states"], json!([
            { "state": "pill.glyphs", "width": 8, "height": 6, "texts": 1, "changed": 0, "share": 0.0, "glyphs": 0.1667 },
            { "state": "pill.moved", "width": 8, "height": 6, "texts": 1, "changed": 8, "share": 0.1667, "glyphs": 0.1667 },
            { "state": "pill.off", "width": 8, "height": 6, "texts": 0, "changed": 24, "share": 0.5, "glyphs": 0.5 },
            { "state": "pill.same", "width": 8, "height": 6, "texts": 0, "changed": 0, "share": 0.0, "glyphs": 0.0 },
        ]));

        // And the moved label and the half-blue state are over it, the one with no screen shot is missing, and the check does not pass
        assert_eq!((&answer["threshold"], &answer["failed"], &answer["missing"], &answer["pass"]), (&json!(0.01), &json!(["pill.moved", "pill.off"]), &json!(["pill.unshot"]), &json!(false)));
        assert!(kept, "both crops of a state are kept for a look, as judged and as drawn");
    }
}
