//! `wf figma sheet` and `wf figma fidelity`: the pixel check of the Figma library against the web render. `sheet` writes
//! the script that lays one skin's drawn states out for a single screenshot; `fidelity` compares that screenshot, state
//! by state, with the screen shots taken beside the captures.
use super::figma::{failed, record, runnable, states, Failure};
use crate::domain::figma_tree::tiles;
use harness_core::golden::{self, Image, Tolerance};
use serde_json::{json, Value};
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

const SHEET: &str = include_str!("figma_sheet.mts");
const SHEET_PAGE: &str = "Fidelity sheet (generated)";
pub(super) const SHEET_SPEC: Spec = Spec { values: &["layers", "skin", "out", "page"], positional: Positional::None, ..Spec::NONE };
pub(super) const FIDELITY_SPEC: Spec = Spec { values: &["layers", "sheet", "boxes", "fingerprints", "out"], positional: Positional::None, ..Spec::NONE };

pub(super) fn sheet(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf figma sheet --layers <dir> --skin <id> --out <file>";
    let (Some(layers), Some(skin), Some(out)) = (p.val("layers"), p.val("skin"), p.val("out")) else {
        return Err(failed("want --layers <dir>, --skin <id> and --out <file>", usage));
    };
    let page = p.val("page").unwrap_or("Library (generated)");
    let all = states(Path::new(layers))?;
    let scale = all[0].capture["screen"]["dpr"].as_f64().unwrap_or(1.0);
    let data = json!({ "page": page, "sheet": SHEET_PAGE, "scale": scale, "tiles": tiles(&all, skin) });
    let text = format!("{}\nreturn await buildSheet({data});\n", runnable(SHEET)?);
    let write = Path::new(out).parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(out, &text));
    write.map_err(|e| failed(format!("cannot write {out}: {e}"), "give --out a file that can be written"))?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "states": all.len(), "skin": skin, "page": page, "sheet": SHEET_PAGE, "scale": scale }))
}

fn picture(path: &Path, next: &'static str) -> Result<Image, Failure> {
    let bytes = std::fs::read(path).map_err(|e| failed(format!("cannot read {}: {e}", path.display()), next))?;
    golden::decode(&bytes).map_err(|e| failed(format!("{} is not a PNG: {e}", path.display()), next))
}

/// A box of four numbers as whole pixels at a scale, or nothing when one of them is not a number.
fn pixels(of: [&Value; 4], scale: f64) -> Option<[usize; 4]> {
    let mut out = [0; 4];
    for (slot, value) in out.iter_mut().zip(of) {
        *slot = (value.as_f64()? * scale).round().max(0.0) as usize;
    }
    Some(out)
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

fn keep(image: &Image, path: &Path) -> Result<(), Failure> {
    let write = golden::encode(image).and_then(|bytes| std::fs::write(path, bytes).map_err(|e| e.to_string()));
    write.map_err(|e| failed(format!("cannot write {}: {e}", path.display()), "give --out a directory that can be written"))
}

pub(super) fn fidelity(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf figma fidelity --layers <dir> --sheet <png> --boxes <file>";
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
        let (mask, width, height) = golden::compare(&figma, &web, &Tolerance::default());
        let changed = mask.iter().filter(|differs| **differs).count();
        let share = changed as f64 / (width * height).max(1) as f64;
        if let Some(out) = p.val("out") {
            keep(&web, &Path::new(out).join(format!("{name}.web.png")))?;
            keep(&figma, &Path::new(out).join(format!("{name}.figma.png")))?;
        }
        if share > threshold {
            over.push(name.clone());
        }
        rows.push(json!({ "state": name, "width": width, "height": height, "changed": changed, "share": (share * 10_000.0).round() / 10_000.0 }));
    }
    let pass = over.is_empty() && missing.is_empty();
    Ok(json!({ "threshold": threshold, "states": rows, "failed": over, "missing": missing, "pass": pass }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wf_kit::args::parse_spec;
    const CANVAS: &str = include_str!("figma_canvas_double.mts");

    fn args(of: &[&str]) -> Vec<String> {
        of.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn given_a_drawn_library_when_the_sheet_script_runs_twice_then_one_sheet_holds_each_drawn_state_at_the_render_scale() {
        // Given two states of one item drawn on a canvas at 24 by 24, captured at three device pixels a point
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-figma-sheet-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "origin": { "x": 24, "y": 24 }, "backdrop": { "hex": "#0a0a0b", "alpha": 1 },
            "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 24, "height": 24 } });
        for state in ["default", "filled"] {
            std::fs::write(layers.join(format!("icon.{state}.json")), capture.to_string()).unwrap();
        }
        let at = |path: &Path| path.to_str().unwrap().to_string();
        let drawing = args(&["--layers", &at(&layers), "--skin", "orca", "--out", &at(&out)]);
        super::super::figma::script(&parse_spec(&drawing, &super::super::figma::SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(out.join("orca-01.js")).unwrap();

        // And a third state captured since, which Figma does not hold yet
        std::fs::write(layers.join("icon.pressed.json"), capture.to_string()).unwrap();

        // When the sheet script is written and run twice
        let script = out.join("sheet.js");
        let answer = sheet(&parse_spec(&args(&["--layers", &at(&layers), "--skin", "orca", "--out", &at(&script)]), &SHEET_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let lay = std::fs::read_to_string(&script).unwrap();
        let double = super::super::driver::page_script(CANVAS).unwrap();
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

        // And the second run replaced the first sheet: the library page and one sheet page, each tile an instance on its backdrop
        let pages = ran[2].as_array().unwrap();
        let names: Vec<&str> = pages.iter().map(|page| page["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Library (generated)", "Fidelity sheet (generated)"]);
        let tile = &pages[1]["children"][0]["children"][1];
        assert_eq!((&tile["name"], &tile["x"], &tile["clipsContent"]), (&json!("icon.filled"), &json!(88), &json!(true)));
        assert_eq!(tile["fills"][0]["color"], json!({ "r": 10.0 / 255.0, "g": 10.0 / 255.0, "b": 11.0 / 255.0 }));
        assert_eq!((&tile["children"][0]["type"], &tile["children"][0]["width"]), (&json!("INSTANCE"), &json!(72)));
    }

    fn filled(width: usize, height: usize, colour: [u8; 4]) -> Image {
        Image { width, height, rgba: colour.repeat(width * height) }
    }

    fn block(image: &mut Image, [x, y, width, height]: [usize; 4], colour: [u8; 4]) {
        for row in y..y + height {
            for column in x..x + width {
                let at = (row * image.width + column) * 4;
                image.rgba[at..at + 4].copy_from_slice(&colour);
            }
        }
    }

    #[test]
    fn given_a_sheet_and_screen_shots_when_fidelity_runs_then_each_state_gets_its_changed_share_and_the_ones_over_the_threshold_fail() {
        // Given three states captured at two device pixels a point, the element 4 by 3 at (2, 1): red on a dark screen
        let dir = std::env::temp_dir().join(format!("wf-figma-fidelity-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let (dark, red, blue) = ([10, 10, 11, 255], [255, 0, 0, 255], [0, 0, 255, 255]);
        let capture = json!({ "screen": { "width": 10, "height": 6, "dpr": 2 }, "origin": { "x": 2, "y": 1 }, "backdrop": null,
            "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 4, "height": 3 } });
        let mut screen = filled(20, 12, dark);
        block(&mut screen, [4, 2, 8, 6], red);
        for state in ["same", "off", "unshot"] {
            std::fs::write(layers.join(format!("pill.{state}.json")), capture.to_string()).unwrap();
            if state != "unshot" {
                std::fs::write(layers.join(format!("pill.{state}.png")), golden::encode(&screen).unwrap()).unwrap();
            }
        }

        // And a sheet whose first tile is that red box and whose second has its right half in blue
        let mut tiles = filled(40, 6, dark);
        block(&mut tiles, [0, 0, 8, 6], red);
        block(&mut tiles, [24, 0, 4, 6], red);
        block(&mut tiles, [28, 0, 4, 6], blue);
        let (sheet, boxes) = (dir.join("sheet.png"), dir.join("boxes.json"));
        std::fs::write(&sheet, golden::encode(&tiles).unwrap()).unwrap();
        std::fs::write(&boxes, json!({ "boxes": { "pill.same": [0, 0, 8, 6], "pill.off": [24, 0, 8, 6], "pill.unshot": [0, 0, 8, 6] } }).to_string()).unwrap();

        // When fidelity runs with no record, so at the default threshold of one pixel in a hundred
        let at = |path: &Path| path.to_str().unwrap().to_string();
        let call = args(&["--layers", &at(&layers), "--sheet", &at(&sheet), "--boxes", &at(&boxes), "--fingerprints", &at(&dir.join("none.json")), "--out", &at(&dir.join("crops"))]);
        let answer = fidelity(&parse_spec(&call, &FIDELITY_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let kept = dir.join("crops/pill.off.figma.png").is_file() && dir.join("crops/pill.off.web.png").is_file();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the half-blue state is over it, the one with no screen shot is missing, and the check does not pass
        assert_eq!(answer["states"], json!([
            { "state": "pill.off", "width": 8, "height": 6, "changed": 24, "share": 0.5 },
            { "state": "pill.same", "width": 8, "height": 6, "changed": 0, "share": 0.0 },
        ]));
        assert_eq!((&answer["threshold"], &answer["failed"], &answer["missing"], &answer["pass"]), (&json!(0.01), &json!(["pill.off"]), &json!(["pill.unshot"]), &json!(false)));
        assert!(kept, "both crops of a state are kept for a look");
    }
}
