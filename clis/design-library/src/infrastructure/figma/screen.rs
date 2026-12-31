//! `wf design screen` and `wf design layout`: the check of a screen drawn in Figma from library instances. `screen` writes
//! the script that reads the screen's frames; `layout` judges one skin's frame from that answer, the skin's captures
//! and the layers of the real screen.
use crate::infrastructure::figma::{failed, runnable, states, Failure};
use crate::infrastructure::showcase::fidelity::{differing, picture};
use harness_core::golden::Image;
use crate::domain::screen::judge::{by_hand, judge, Specimens};
use crate::domain::library::tree::{set_name, State};
use serde_json::{json, Value};
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

const SCREEN: &str = include_str!("screen.mts");
/// The skin the app ships in: the other skins' screens are compared with its screen.
const BASE: &str = "tamagui";
pub(crate) const SCREEN_SPEC: Spec = Spec { values: &["name", "page", "out"], positional: Positional::None, ..Spec::NONE };
pub(crate) const LAYOUT_SPEC: Spec = Spec { values: &["screens", "skin", "base", "base-layers", "layers", "real", "tokens", "figma-shot", "real-shot"], positional: Positional::None, ..Spec::NONE };

pub(crate) fn screen(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf design screen --name <text> --out <file> [--page <name>]";
    let (Some(name), Some(out)) = (p.val("name"), p.val("out")) else {
        return Err(failed("want --name <text> and --out <file>", usage));
    };
    let page = p.val("page").unwrap_or("Exploration");
    let text = format!("{}\nreturn await readScreens({});\n", runnable(SCREEN)?, json!({ "page": page, "name": name }));
    let write = Path::new(out).parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(out, &text));
    write.map_err(|e| failed(format!("cannot write {out}: {e}"), "give --out a file that can be written"))?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "page": page, "name": name }))
}

fn by_set(captures: &[State]) -> Specimens<'_> {
    captures.iter().map(|state| ((set_name(&state.item), state.state.clone()), &state.capture["root"])).collect()
}

fn json_file(path: &str, next: &'static str) -> Result<Value, Failure> {
    let text = std::fs::read_to_string(path).map_err(|e| failed(format!("cannot read {path}: {e}"), next))?;
    serde_json::from_str(&text).map_err(|e| failed(format!("{path} is not JSON: {e}"), next))
}

/// A picture a whole number of times as large as `width` by `height`, each block of device pixels averaged into its
/// one point; any other picture as it is. So the count does not hang on who scaled the screen shot down, or how.
fn averaged(image: Image, width: usize, height: usize) -> Image {
    let times = image.width / width.max(1);
    if times < 2 || image.width != width * times || image.height != height * times {
        return image;
    }
    let block = |x: usize, y: usize, channel: usize| {
        let sum: usize = (0..times * times).map(|n| usize::from(image.rgba[((y * times + n / times) * image.width + x * times + n % times) * 4 + channel])).sum();
        ((sum + times * times / 2) / (times * times)) as u8
    };
    let rgba = (0..width * height * 4).map(|at| block(at / 4 % width, at / 4 / width, at % 4)).collect();
    Image { width, height, rgba }
}

pub(crate) fn layout(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf design layout --screens <file> --skin <id> --layers <dir> --real <file> [--base-layers <dir>]";
    let (Some(screens), Some(skin), Some(layers), Some(real)) = (p.val("screens"), p.val("skin"), p.val("layers"), p.val("real")) else {
        return Err(failed("want --screens <file>, --skin <id>, --layers <dir> and --real <file>", usage));
    };
    let base = p.val("base").unwrap_or(BASE);
    let answer = json_file(screens, "save what the script of wf design screen answered as it is")?;
    let all = answer["screens"].as_array().map(Vec::as_slice).unwrap_or_default();
    let of = |wanted: &str| {
        let found = all.iter().find(|screen| screen["skins"] == json!([wanted]));
        let held: Vec<String> = all.iter().map(|screen| format!("{} {}", screen["name"], screen["skins"])).collect();
        found.ok_or_else(|| failed(format!("no screen drawn in the skin {wanted} alone; the answer holds: {}", held.join(", ")), "draw the screen once per skin, every instance bound to the skin's mode, then read it again"))
    };
    let drawn = of(skin)?;
    let captures = states(Path::new(layers))?;
    let base_captures = match (skin == base, p.val("base-layers")) {
        (true, _) => Vec::new(),
        (false, Some(dir)) => states(Path::new(dir))?,
        (false, None) => return Err(failed(format!("want --base-layers <dir>: the captures of the skin {base}, which say what its tap targets are"), usage)),
    };
    let (specimens, base_specimens) = (by_set(&captures), by_set(&base_captures));
    let against = if skin == base { None } else { Some((of(base)?, &base_specimens)) };
    let real = json_file(real, "capture the real screen in this skin with wf browser layers --id <the screen's test id> --out")?;
    if !real["root"].is_object() {
        return Err(failed("the real screen's capture has no root layer", "capture it again with wf browser layers --out"));
    }
    let mut result = judge(drawn, against, &specimens, &real["root"]).map_err(|e| failed(e, usage))?;
    let [unbound, foreign] = by_hand(drawn, &crate::infrastructure::figma::tokens::source(p)?);
    if !(unbound.is_empty() && foreign.is_empty()) {
        result["pass"] = json!(false);
    }
    result["unbound"] = json!(unbound);
    result["foreign"] = json!(foreign);
    result["skin"] = json!(skin);
    result["base"] = json!(against.map(|_| base));
    result["pixels"] = match (p.val("figma-shot"), p.val("real-shot")) {
        (Some(figma), Some(app)) => {
            let next = "give both pictures as PNG: the frame's screenshot, and the real screen's at that size or a whole multiple of it";
            let frame = picture(Path::new(figma), next)?;
            let (changed, width, height) = differing(&frame, &averaged(picture(Path::new(app), next)?, frame.width, frame.height));
            json!({ "changed": changed, "of": width * height, "share": changed as f64 / (width * height).max(1) as f64 })
        }
        (None, None) => Value::Null,
        _ => return Err(failed("want both --figma-shot <png> and --real-shot <png>, or neither", usage)),
    };
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use harness_core::golden;
    use wf_kit::args::parse_spec;


    fn args(all: &[&str]) -> Vec<String> {
        all.iter().map(|one| one.to_string()).collect()
    }

    #[test]
    fn given_a_screen_drawn_from_an_instance_when_its_script_runs_and_the_answer_is_judged_then_the_layout_is_reported() {
        // Given a page with a screen of 300 by 400: a list that scrolls, holding an instance of a bar stretched to 300
        // wide whose label is hidden, and a second frame on the page that is no such screen
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-screen-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let draw = r#"
            const page = figma.createPage(); page.name = 'Exploration';
            const bar = figma.createComponent(); bar.name = 'Skin=orca, State=default'; bar.resize(200, 48);
            const cell = figma.createFrame(); cell.name = 'Cell'; cell.resize(200, 48); bar.appendChild(cell);
            const label = figma.createText(); label.name = 'Go'; label.characters = 'Go'; label.visible = false; cell.appendChild(label);
            const set = figma.combineAsVariants([bar], page); set.name = 'Bar';
            const screen = figma.createFrame(); screen.name = 'Home / orca'; screen.resize(300, 400); screen.x = 1000; screen.layoutMode = 'VERTICAL'; page.appendChild(screen);
            const list = figma.createFrame(); list.name = 'List'; list.resize(300, 400); list.clipsContent = true; list.overflowDirection = 'VERTICAL'; list.layoutMode = 'VERTICAL'; screen.appendChild(list);
            const placed = bar.createInstance(); placed.componentProperties = { Skin: { value: 'orca' }, State: { value: 'default' } };
            placed.resize(300, 48); placed.y = 100; placed.children[0].resize(300, 48); list.appendChild(placed);
            const other = figma.createFrame(); other.name = 'Notes'; page.appendChild(other);
        "#;
        let at = |path: &Path| path.to_str().unwrap().to_string();

        // When the reading script is written and run on that canvas
        let script = dir.join("screen.js");
        let wrote = screen(&parse_spec(&args(&["--name", "Home", "--out", &at(&script)]), &SCREEN_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let read = std::fs::read_to_string(&script).unwrap();
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\n{draw}\nconst read = async () => {{ {read} }};\nconsole.log(JSON.stringify(await read()));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let ran = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((ran.code, ran.timed_out), (0, false), "{}", ran.stderr);
        let answer: Value = serde_json::from_str(&ran.stdout).unwrap();

        // Then the answer holds that screen alone: its layers from its own corner, the instance with what it picks
        assert_eq!((&wrote["page"], &wrote["name"]), (&json!("Exploration"), &json!("Home")));
        assert_eq!(answer["screens"].as_array().unwrap().len(), 1, "{answer}");
        let one = &answer["screens"][0];
        assert_eq!((&one["name"], &one["skins"], &one["size"]), (&json!("Home / orca"), &json!(["orca"]), &json!([300, 400])));
        assert_eq!(one["layers"], json!([[-1, "f", "List", 0, 0, 300, 400, "cv"], [0, "i", "Skin=orca, State=default", 0, 100, 300, 48, ["Bar", "default", "orca", ""]], [1, "f", "Cell", 0, 100, 300, 48]]), "the hidden label is left out");

        // And when that answer is judged against the bar's capture and a real screen whose bar is 3 points lower
        let answered = dir.join("answer.json");
        std::fs::write(&answered, answer.to_string()).unwrap();
        let capture = json!({ "screen": { "width": 300, "height": 400, "dpr": 3 }, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 200, "height": 48, "components": ["Bar"],
            "children": [{ "type": "frame", "name": "Cell", "x": 0, "y": 0, "width": 200, "height": 48, "role": "tab" }] } });
        std::fs::write(layers.join("bar.default.json"), capture.to_string()).unwrap();
        let real = dir.join("real.json");
        std::fs::write(&real, json!({ "root": { "type": "frame", "name": "Home", "x": 0, "y": 0, "width": 300, "height": 400, "children": [{ "type": "frame", "name": "div", "x": 0, "y": 103, "width": 300, "height": 48, "components": ["Bar"] }] } }).to_string()).unwrap();
        let judging = |skin: &str, more: &[&str]| {
            let named = ["--screens", &at(&answered), "--skin", skin, "--base", "orca", "--layers", &at(&layers), "--real", &at(&real)];
            layout(&parse_spec(&args(&[&named, more].concat()), &LAYOUT_SPEC).unwrap()).map_err(|f| f.error)
        };
        let (judged, absent) = (judging("orca", &[]).unwrap(), judging("rn", &[]).unwrap_err());
        let unbased = layout(&parse_spec(&args(&["--screens", &at(&answered), "--skin", "orca", "--layers", &at(&layers), "--real", &at(&real)]), &LAYOUT_SPEC).unwrap()).map_err(|f| f.error).unwrap_err();
        // And with the frame's picture of 2 by 2 points and the real screen's at 3 device pixels a point: its blocks
        // white, black where the frame is white, three greys around the frame's grey, and black
        let shot = |name: &str, side: usize, grey: &dyn Fn(usize, usize) -> u8| {
            let rgba = (0..side * side).flat_map(|n| [grey(n % side, n / side); 3].into_iter().chain([255])).collect();
            let path = dir.join(name);
            std::fs::write(&path, golden::encode(&Image { width: side, height: side, rgba }).unwrap()).unwrap();
            at(&path)
        };
        let frame_shot = shot("frame.png", 2, &|x, y| [[255, 255], [128, 0]][y][x]);
        let real_shot = shot("real.png", 6, &|x, y| match (x / 3, y / 3) {
            (0, 0) => 255,
            (0, 1) => [98, 128, 158][x % 3],
            _ => 0,
        });
        let pictured = judging("orca", &["--figma-shot", &frame_shot, "--real-shot", &real_shot]).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then it passes 3 points off the app, with no base to compare since it is the base; and a skin not drawn is an error
        assert_eq!((&judged["pass"], &judged["worst"], &judged["skin"], &judged["base"], &judged["pixels"]), (&json!(true), &json!(3.0), &json!("orca"), &Value::Null, &Value::Null), "{judged}");
        assert_eq!(absent, "no screen drawn in the skin rn alone; the answer holds: \"Home / orca\" [\"orca\"]");
        // And a skin that is not the base wants the base's captures
        assert_eq!(unbased, "want --base-layers <dir>: the captures of the skin tamagui, which say what its tap targets are");
        // And each block of device pixels counts as the one point it is: one of the four differs
        assert_eq!(pictured["pixels"], json!({ "changed": 1, "of": 4, "share": 0.25 }));
    }

    #[test]
    fn given_a_screen_with_values_set_by_hand_when_judged_then_each_is_named_with_the_token_that_holds_it() {
        // Given tokens 8 and 18 as spaces and 12 as a radius
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-by-hand-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let tokens = dir.join("tokens.ts");
        std::fs::write(&tokens, "export const tokens = {\n  space: {\n    2: 8,\n    4.5: 18,\n  },\n  size: {\n    sm: 13,\n  },\n  radius: {\n    lg: 12,\n  },\n};\n").unwrap();
        // And a screen whose frame follows the skin's backdrop and keeps 59 clear above, holding: a body with a grey
        // of its own, a gap of 8 and 3 above set by hand, 18 to the left from the token and a corner from a variable
        // of the author's own; a frame that places its child freely; a rectangle; a text; and a bar from the library
        let draw = r#"
            const page = figma.createPage(); page.name = 'Exploration';
            const held = (collection, name, type, value) => { const one = figma.variables.createVariable(name, collection, type); one.setValueForMode(collection.modes[0].modeId, value); return one; };
            const backdrop = held(figma.variables.createVariableCollection('Skin'), 'backdrop', 'COLOR', { r: 0, g: 0, b: 0, a: 1 });
            const wide = held(figma.variables.createVariableCollection('Space'), 'space/4_5', 'FLOAT', 18);
            const mine = held(figma.variables.createVariableCollection('Mine'), 'corner', 'FLOAT', 12);
            const bar = figma.createComponent(); bar.name = 'Skin=orca, State=default'; bar.resize(300, 48);
            const set = figma.combineAsVariants([bar], page); set.name = 'Bar';
            const screen = figma.createFrame(); screen.name = 'Home / orca'; screen.resize(300, 400); page.appendChild(screen);
            Object.assign(screen, { layoutMode: 'VERTICAL', primaryAxisSizingMode: 'FIXED', itemSpacing: 0, paddingTop: 59, paddingLeft: 0, paddingRight: 0, paddingBottom: 0 });
            screen.resize(300, 400);
            screen.fills = [figma.variables.setBoundVariableForPaint({ type: 'SOLID', color: { r: 0, g: 0, b: 0 } }, 'color', backdrop)];
            const body = figma.createFrame(); body.name = 'Body'; body.resize(300, 120); body.y = 59; screen.appendChild(body);
            Object.assign(body, { layoutMode: 'VERTICAL', primaryAxisSizingMode: 'FIXED', itemSpacing: 8, paddingTop: 3, paddingLeft: 18, paddingRight: 0, paddingBottom: 0, topLeftRadius: 12, topRightRadius: 12, bottomRightRadius: 0, bottomLeftRadius: 0 });
            body.resize(300, 120);
            body.fills = [{ type: 'SOLID', color: { r: 0.2, g: 0.2, b: 0.2 } }];
            body.setBoundVariable('paddingLeft', wide); body.setBoundVariable('topLeftRadius', mine); body.setBoundVariable('topRightRadius', mine);
            const placed = bar.createInstance(); placed.componentProperties = { Skin: { value: 'orca' }, State: { value: 'default' } }; placed.y = 3; body.appendChild(placed);
            const loose = figma.createFrame(); loose.name = 'Loose'; loose.resize(300, 40); loose.y = 179; screen.appendChild(loose);
            const inner = figma.createFrame(); inner.name = 'Inner'; inner.resize(20, 20); loose.appendChild(inner);
            const line = figma.createRectangle(); line.name = 'Divider'; line.resize(300, 1); line.y = 219; screen.appendChild(line);
            const words = figma.createText(); words.name = 'Caption'; words.characters = 'By hand'; words.textAutoResize = 'NONE'; words.resize(100, 16); words.y = 220; screen.appendChild(words);
        "#;
        let at = |path: &Path| path.to_str().unwrap().to_string();

        // When the screen is read on that canvas and judged against the bar's capture and the app's screen
        let script = dir.join("screen.js");
        screen(&parse_spec(&args(&["--name", "Home", "--out", &at(&script)]), &SCREEN_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let read = std::fs::read_to_string(&script).unwrap();
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\n{draw}\nconst read = async () => {{ {read} }};\nconsole.log(JSON.stringify(await read()));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let ran = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((ran.code, ran.timed_out), (0, false), "{}", ran.stderr);
        let answered = dir.join("answer.json");
        std::fs::write(&answered, &ran.stdout).unwrap();
        std::fs::write(layers.join("bar.default.json"), json!({ "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 300, "height": 48, "components": ["Bar"] } }).to_string()).unwrap();
        let real = dir.join("real.json");
        std::fs::write(&real, json!({ "root": { "type": "frame", "name": "Home", "x": 0, "y": 0, "width": 300, "height": 400, "children": [{ "type": "frame", "name": "div", "x": 0, "y": 62, "width": 300, "height": 48, "components": ["Bar"] }] } }).to_string()).unwrap();
        let named = ["--screens", &at(&answered), "--skin", "orca", "--base", "orca", "--layers", &at(&layers), "--real", &at(&real), "--tokens", &at(&tokens)];
        let judged = layout(&parse_spec(&args(&named), &LAYOUT_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the body's own grey, its gap and the 3 above are named, the gap with the token that holds 8, and its
        // corner as following a variable that is not the code's; so is the frame that lays nothing out
        assert_eq!(judged["unbound"], json!([
            { "layer": "Body", "what": "fill", "value": "#333333", "follows": null, "token": null },
            { "layer": "Body", "what": "gap", "value": 8, "follows": null, "token": "Space/space/2" },
            { "layer": "Body", "what": "padding", "value": 3, "follows": null, "token": null },
            { "layer": "Body", "what": "radius", "value": 12, "follows": "Mine/corner", "token": "Radius/radius/lg" },
            { "layer": "Loose", "what": "layout", "value": "none", "follows": null, "token": null },
        ]), "the screen's bound backdrop, its safe area and the body's bound 18 are not: {judged}");
        // And the rectangle and the text are foreign: neither is a library component
        assert_eq!(judged["foreign"], json!([{ "layer": "Divider", "type": "RECTANGLE" }, { "layer": "Caption", "type": "TEXT" }]));
        // And the screen fails on these alone: its one instance sits where the app's does
        assert_eq!((&judged["pass"], &judged["worst"], &judged["overflow"], &judged["missing"]), (&json!(false), &json!(0.0), &json!([]), &json!([])), "{judged}");
    }
}
