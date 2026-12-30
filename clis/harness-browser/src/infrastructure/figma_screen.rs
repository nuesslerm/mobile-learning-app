//! `wf figma screen` and `wf figma layout`: the check of a screen drawn in Figma from library instances. `screen` writes
//! the script that reads the screen's frames; `layout` judges one skin's frame from that answer, the skin's captures
//! and the layers of the real screen.
use super::figma::{failed, runnable, states, Failure};
use super::figma_fidelity::{differing, picture};
use crate::domain::figma_screen::{judge, Specimens};
use crate::domain::figma_tree::set_name;
use serde_json::{json, Value};
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

const SCREEN: &str = include_str!("figma_screen.mts");
/// The skin the app ships in: the other skins' screens are compared with its screen.
const BASE: &str = "tamagui";
pub(super) const SCREEN_SPEC: Spec = Spec { values: &["name", "page", "out"], positional: Positional::None, ..Spec::NONE };
pub(super) const LAYOUT_SPEC: Spec = Spec { values: &["screens", "skin", "base", "layers", "real", "figma-shot", "real-shot"], positional: Positional::None, ..Spec::NONE };

pub(super) fn screen(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf figma screen --name <text> --out <file> [--page <name>]";
    let (Some(name), Some(out)) = (p.val("name"), p.val("out")) else {
        return Err(failed("want --name <text> and --out <file>", usage));
    };
    let page = p.val("page").unwrap_or("Exploration");
    let text = format!("{}\nreturn await readScreens({});\n", runnable(SCREEN)?, json!({ "page": page, "name": name }));
    let write = Path::new(out).parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(out, &text));
    write.map_err(|e| failed(format!("cannot write {out}: {e}"), "give --out a file that can be written"))?;
    Ok(json!({ "script": out, "chars": text.chars().count(), "page": page, "name": name }))
}

fn json_file(path: &str, next: &'static str) -> Result<Value, Failure> {
    let text = std::fs::read_to_string(path).map_err(|e| failed(format!("cannot read {path}: {e}"), next))?;
    serde_json::from_str(&text).map_err(|e| failed(format!("{path} is not JSON: {e}"), next))
}

pub(super) fn layout(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf figma layout --screens <file> --skin <id> --layers <dir> --real <file>";
    let (Some(screens), Some(skin), Some(layers), Some(real)) = (p.val("screens"), p.val("skin"), p.val("layers"), p.val("real")) else {
        return Err(failed("want --screens <file>, --skin <id>, --layers <dir> and --real <file>", usage));
    };
    let base = p.val("base").unwrap_or(BASE);
    let answer = json_file(screens, "save what the script of wf figma screen answered as it is")?;
    let all = answer["screens"].as_array().map(Vec::as_slice).unwrap_or_default();
    let of = |wanted: &str| {
        let found = all.iter().find(|screen| screen["skins"] == json!([wanted]));
        let held: Vec<String> = all.iter().map(|screen| format!("{} {}", screen["name"], screen["skins"])).collect();
        found.ok_or_else(|| failed(format!("no screen drawn in the skin {wanted} alone; the answer holds: {}", held.join(", ")), "draw the screen once per skin, every instance bound to the skin's mode, then read it again"))
    };
    let drawn = of(skin)?;
    let against = if skin == base { None } else { Some(of(base)?) };
    let captures = states(Path::new(layers))?;
    let specimens: Specimens = captures.iter().map(|state| ((set_name(&state.item), state.state.clone()), &state.capture["root"])).collect();
    let real = json_file(real, "capture the real screen in this skin with wf browser layers --id <the screen's test id> --out")?;
    if !real["root"].is_object() {
        return Err(failed("the real screen's capture has no root layer", "capture it again with wf browser layers --out"));
    }
    let mut result = judge(drawn, against, &specimens, &real["root"]).map_err(|e| failed(e, usage))?;
    result["skin"] = json!(skin);
    result["base"] = json!(against.map(|_| base));
    result["pixels"] = match (p.val("figma-shot"), p.val("real-shot")) {
        (Some(figma), Some(app)) => {
            let next = "give both pictures as PNG at the same size: the frame's screenshot and the real screen's";
            let (changed, width, height) = differing(&picture(Path::new(figma), next)?, &picture(Path::new(app), next)?);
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
    use wf_kit::args::parse_spec;

    const CANVAS: &str = include_str!("figma_canvas_double.mts");

    fn args(all: &[&str]) -> Vec<String> {
        all.iter().map(|one| one.to_string()).collect()
    }

    #[test]
    fn given_a_screen_drawn_from_an_instance_when_its_script_runs_and_the_answer_is_judged_then_the_layout_is_reported() {
        // Given a page with a screen of 300 by 400: a list that scrolls, holding an instance of a bar stretched to 300
        // wide whose label is hidden, and a second frame on the page that is no such screen
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-figma-screen-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let draw = r#"
            const page = figma.createPage(); page.name = 'Exploration';
            const bar = figma.createComponent(); bar.name = 'Skin=orca, State=default'; bar.resize(200, 48);
            const cell = figma.createFrame(); cell.name = 'Cell'; cell.resize(200, 48); bar.appendChild(cell);
            const label = figma.createText(); label.name = 'Go'; label.characters = 'Go'; label.visible = false; cell.appendChild(label);
            const set = figma.combineAsVariants([bar], page); set.name = 'Bar';
            const screen = figma.createFrame(); screen.name = 'Home / orca'; screen.resize(300, 400); screen.x = 1000; page.appendChild(screen);
            const list = figma.createFrame(); list.name = 'List'; list.resize(300, 400); list.clipsContent = true; list.overflowDirection = 'VERTICAL'; screen.appendChild(list);
            const placed = bar.createInstance(); placed.componentProperties = { Skin: { value: 'orca' }, State: { value: 'default' } };
            placed.resize(300, 48); placed.y = 100; placed.children[0].resize(300, 48); list.appendChild(placed);
            const other = figma.createFrame(); other.name = 'Notes'; page.appendChild(other);
        "#;
        let at = |path: &Path| path.to_str().unwrap().to_string();

        // When the reading script is written and run on that canvas
        let script = dir.join("screen.js");
        let wrote = screen(&parse_spec(&args(&["--name", "Home", "--out", &at(&script)]), &SCREEN_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let read = std::fs::read_to_string(&script).unwrap();
        let double = super::super::driver::page_script(CANVAS).unwrap();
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
        let judging = |skin: &str| layout(&parse_spec(&args(&["--screens", &at(&answered), "--skin", skin, "--base", "orca", "--layers", &at(&layers), "--real", &at(&real)]), &LAYOUT_SPEC).unwrap()).map_err(|f| f.error);
        let (judged, absent) = (judging("orca").unwrap(), judging("rn").unwrap_err());
        std::fs::remove_dir_all(&dir).unwrap();

        // Then it passes 3 points off the app, with no base to compare since it is the base; and a skin not drawn is an error
        assert_eq!((&judged["pass"], &judged["worst"], &judged["skin"], &judged["base"], &judged["pixels"]), (&json!(true), &json!(3.0), &json!("orca"), &Value::Null, &Value::Null), "{judged}");
        assert_eq!(absent, "no screen drawn in the skin rn alone; the answer holds: \"Home / orca\" [\"orca\"]");
    }
}
