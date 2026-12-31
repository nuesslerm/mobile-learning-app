//! `wf design sheet` and `wf design fidelity`: one skin's drawn states laid out for a single picture, and how far each
//! is from its web render.
use super::Wiring;
use crate::application::fidelity::Fidelity;
use crate::application::ports::{Place, Sources};
use crate::application::{draw, failed, fidelity as compare, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

pub(super) const SHEET_SPEC: Spec = Spec { values: &["layers", "skin", "out", "page", "scheme"], positional: Positional::None, ..Spec::NONE };
pub(super) const FIDELITY_SPEC: Spec = Spec { values: &["layers", "sheet", "boxes", "fingerprints", "out"], positional: Positional::None, ..Spec::NONE };

pub(super) fn sheet(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let usage = "wf design sheet --layers <dir> --skin <id> --out <file> [--scheme light|dark]";
    let (Some(layers), Some(skin), Some(out)) = (p.val("layers"), p.val("skin"), p.val("out")) else {
        return Err(failed("want --layers <dir>, --skin <id> and --out <file>", usage));
    };
    let scheme = match p.val("scheme") {
        Some("light") => Some("Light"),
        Some("dark") => Some("Dark"),
        Some(_) => return Err(failed("--scheme wants light or dark", usage)),
        None => None,
    };
    let page = p.val("page").unwrap_or(super::library::PAGE);
    draw::sheet(&*wired.canvas(Place::default()), &*wired.showcase(Sources::default()), Path::new(layers), skin, page, scheme, Path::new(out))
}

pub(super) fn fidelity(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let usage = "wf design fidelity --layers <dir> --sheet <png> --boxes <file>";
    let (Some(layers), Some(sheet), Some(boxes)) = (p.val("layers"), p.val("sheet"), p.val("boxes")) else {
        return Err(failed("want --layers <dir>, --sheet <png> and --boxes <file>", usage));
    };
    let ask = Fidelity { layers: Path::new(layers), sheet: Path::new(sheet), boxes: Path::new(boxes), out: p.val("out").map(Path::new), usage };
    compare::fidelity(&*wired.canvas(super::recorded(p)), &*wired.showcase(Sources::default()), &ask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use harness_core::golden::{self, Image};
    use serde_json::json;

    fn sheet(p: &Parsed) -> Result<Value, Failure> {
        super::sheet(p, &crate::di::Wired)
    }

    fn fidelity(p: &Parsed) -> Result<Value, Failure> {
        super::fidelity(p, &crate::di::Wired)
    }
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
        crate::api::library::script(&parse_spec(&drawing, &crate::api::library::SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap();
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
    fn given_states_too_tall_for_one_picture_in_narrow_rows_when_the_sheet_script_runs_then_the_rows_are_wider_or_it_says_none_fits() {
        // Given three states drawn 500 points wide, captured at three device pixels a point: 6,000 points tall, then 11,000
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-sheet-tall-{}", std::process::id()));
        let at = |path: &Path| path.to_str().unwrap().to_string();
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let run = |name: &str, tall: u32| {
            let (layers, out) = (dir.join(name).join("layers"), dir.join(name).join("out"));
            std::fs::create_dir_all(&layers).unwrap();
            let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 500, "height": tall } });
            for state in ["a", "b", "c"] {
                std::fs::write(layers.join(format!("list.{state}.json")), capture.to_string()).unwrap();
            }
            let drawing = args(&["--layers", &at(&layers), "--skin", "orca", "--out", &at(&out)]);
            crate::api::library::script(&parse_spec(&drawing, &crate::api::library::SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap();
            let draw = std::fs::read_to_string(out.join("orca-01.js")).unwrap();
            let script = out.join("sheet.js");
            sheet(&parse_spec(&args(&["--layers", &at(&layers), "--skin", "orca", "--out", &at(&script)]), &SHEET_SPEC).unwrap()).map_err(|f| f.error).unwrap();
            let lay = std::fs::read_to_string(&script).unwrap();
            let program = dir.join(format!("{name}.mjs"));
            std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\nawait (async () => {{ {draw} }})();\nconsole.log(JSON.stringify(await (async () => {{ {lay} }})()));")).unwrap();
            wf_kit::proc::capture(&std::env::var("WF_NODE").unwrap_or_else(|_| "node".into()), &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)))
        };

        // When the sheet script runs on each
        let (fitted, refused) = (run("fits", 6000), run("never", 11000));
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the first stand in one row: two rows of the usual width would be 36,016 pixels tall, more than Figma renders
        assert_eq!((fitted.code, fitted.timed_out), (0, false), "{}", fitted.stderr);
        let laid: Value = serde_json::from_str(&fitted.stdout).unwrap();
        assert_eq!(laid["boxes"], json!({ "list.a": [0, 0, 1500, 18000], "list.b": [1516, 0, 1500, 18000], "list.c": [3032, 0, 1500, 18000] }));
        assert_eq!((&laid["width"], &laid["height"]), (&json!(4532), &json!(18000)));

        // And the second, one state of which is already 33,000 pixels tall, fail and say that no sheet holds them
        assert_ne!(refused.code, 0);
        assert!(refused.stderr.contains("the 3 states fit no sheet of 32768 pixels a side"), "{}", refused.stderr);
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
            crate::api::library::script(&parse_spec(&asked, &crate::api::library::SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap();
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
