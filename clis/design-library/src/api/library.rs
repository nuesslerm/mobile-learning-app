//! `wf design script`, `stale` and `coverage`: the library drawn from captured states, what it is behind on, and which
//! members of the skin it cannot draw yet.
use super::Wiring;
use crate::application::coverage::MeasureCoverage;
use crate::application::draw::{ArrangePages, DrawLibrary};
use crate::application::ports::{Place, Sources};
use crate::application::stale::FindStale;
use crate::application::{failed, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

pub(crate) const SPEC: Spec = Spec { values: &["layers", "light", "skin", "page", "font", "out", "max-chars", "fingerprints"], flags: &["bind", "arrange"], positional: Positional::None, ..Spec::NONE };
pub(super) const COVERAGE_SPEC: Spec = Spec { values: &["contract", "showcase", "catalog", "fingerprints"], positional: Positional::None, ..Spec::NONE };
pub(super) const STALE_SPEC: Spec = Spec { values: &["layers", "export", "skin", "scheme", "fingerprints", "out", "catalog", "timeout"], flags: &["write", "sources"], positional: Positional::None, ..Spec::NONE };

pub(super) const STRUCTURE_SPEC: Spec = Spec { values: &["layers", "skins", "page", "on", "out"], flags: &["check"], positional: Positional::None, ..Spec::NONE };

/// The page of the library file that holds the component sets, and the skins in the order of their columns.
pub(super) const PAGE: &str = "Components";
const SKINS: &str = "tamagui,orca,rn,shadcn";

pub(crate) fn script(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let usage = "wf design script --layers <dir> [--light <dir> [--bind] | --arrange] --skin <id> --out <dir>";
    let (Some(layers), Some(skin), Some(out)) = (p.val("layers"), p.val("skin"), p.val("out")) else {
        return Err(failed("want --layers <dir>, --skin <id> and --out <dir>", usage));
    };
    let most = match p.val("max-chars").map(str::parse) {
        None => None,
        Some(Ok(n)) => Some(n),
        Some(Err(_)) => return Err(failed("--max-chars wants a whole number", usage)),
    };
    let ask = DrawLibrary {
        layers: Path::new(layers),
        light: p.val("light").map(Path::new),
        bind: p.flag("bind"),
        arrange: p.flag("arrange"),
        skin,
        page: p.val("page").unwrap_or(PAGE),
        font: p.val("font"),
        out: Path::new(out),
        most,
        usage,
    };
    wired.design(super::recorded(p), Sources::default()).run(ask)
}

fn names(list: &str) -> Vec<&str> {
    list.split(',').map(str::trim).filter(|name| !name.is_empty()).collect()
}

pub(super) fn structure(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let usage = "wf design structure --layers <dir> --out <file> [--skins <id,id,...>] [--page <name>] [--on <page,page,...>] [--check]";
    let (Some(layers), Some(out)) = (p.val("layers"), p.val("out")) else {
        return Err(failed("want --layers <dir> and --out <file>", usage));
    };
    let skins = names(p.val("skins").unwrap_or(SKINS));
    let on = names(p.val("on").unwrap_or_default());
    if skins.is_empty() {
        return Err(failed("--skins names no skin", usage));
    }
    let ask = ArrangePages { layers: Path::new(layers), skins: &skins, page: p.val("page").unwrap_or(PAGE), check: p.flag("check"), on: &on, out: Path::new(out) };
    wired.design(Place::default(), Sources::default()).run(ask)
}

pub(super) fn stale(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let usage = "wf design stale --export <dir> [--skin <id>] [--scheme light|dark], wf design stale --layers <dir> --skin <id> [--scheme light|dark], or wf design stale --sources";
    let ask = FindStale {
        layers: p.val("layers").map(Path::new),
        export: p.val("export"),
        skin: p.val("skin"),
        scheme: p.val("scheme"),
        sources: p.flag("sources"),
        write: p.flag("write"),
        keep: p.val("out").map(Path::new),
        usage,
    };
    wired.design(super::recorded(p), super::capture::sources(p)?).run(ask)
}

pub(super) fn coverage(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let at = Sources { contract: p.val("contract").map(str::to_string), items: p.val("showcase").map(str::to_string), catalog: p.val("catalog").map(str::to_string), ..Sources::default() };
    wired.design(super::recorded(p), at).run(MeasureCoverage { usage: "wf design coverage [--contract <file>] [--showcase <dir>] [--catalog <file>] [--fingerprints <file>]" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::Canvas;
    use crate::infrastructure::figma::FigmaCanvas;
    use serde_json::json;
    use wf_kit::args::parse_spec;

    fn script(p: &Parsed) -> Result<Value, Failure> {
        super::script(p, &crate::di::Wired)
    }

    fn stale(p: &Parsed) -> Result<Value, Failure> {
        super::stale(p, &crate::di::Wired)
    }

    fn coverage(p: &Parsed) -> Result<Value, Failure> {
        super::coverage(p, &crate::di::Wired)
    }

    /// The script run twice on one canvas double, `between` run in the middle: `[first answer, second answer, the pages as drawn, the variable collections]`.
    fn run_twice(script: &str, dir: &Path, between: &str) -> Value {
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\nconst run = async () => {{ {script} }};\nconst first = await run(); {between}; const second = await run();\nconsole.log(JSON.stringify([first, second, canvas.pages(), canvas.variables()]));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let out = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((out.code, out.timed_out), (0, false), "{}", out.stderr);
        serde_json::from_str(&out.stdout).unwrap()
    }

    /// The script run once on a canvas double, then `after`, which may set `then`: `[the answer, then, the pages as drawn]`.
    fn run_then(script: &str, dir: &Path, after: &str) -> Value {
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\nconst first = await (async () => {{ {script} }})();\nlet then = null;\n{after}\nconsole.log(JSON.stringify([first, then, canvas.pages()]));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let out = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((out.code, out.timed_out), (0, false), "{}", out.stderr);
        serde_json::from_str(&out.stdout).unwrap()
    }

    /// A capture of the card `root` written as `card.default` under `dir/layers`, and the arguments that name it.
    fn card(dir: &Path, root: Value) -> Vec<String> {
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        std::fs::write(layers.join("card.default.json"), json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": root }).to_string()).unwrap();
        ["--layers", layers.to_str().unwrap(), "--skin", "orca"].iter().map(|s| s.to_string()).collect()
    }

    fn painted(name: &str, at: [f64; 4], more: Value) -> Value {
        let mut layer = json!({ "type": "frame", "name": name, "x": at[0], "y": at[1], "width": at[2], "height": at[3], "fill": { "hex": "#1c1c1e", "alpha": 1 } });
        layer.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        layer
    }

    /// A bordered card laid out as a row with a gap of 8 inside 12 and 16 of padding: an icon box and a label that grows.
    fn row_card() -> Value {
        let side = json!({ "width": 1, "color": { "hex": "#333333", "alpha": 1 } });
        painted("ShowcaseSpecimen", [0.0, 0.0, 300.0, 62.0], json!({ "border": { "top": side, "right": side, "bottom": side, "left": side },
            "layout": { "direction": "row", "gap": 8, "padding": [12, 16, 12, 16], "justify": "flex-start", "align": "center", "wrap": false },
            "children": [painted("Icon", [17.0, 21.0, 20.0, 20.0], json!({})), painted("Label", [45.0, 13.0, 238.0, 36.0], json!({ "grow": 1 }))] }))
    }

    #[test]
    fn given_a_card_captured_as_a_flex_row_when_its_script_runs_then_it_is_an_auto_layout_that_widens_its_label_with_it() {
        // Given the card's capture
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-arrange-{}", std::process::id()));
        let mut args = card(&dir, row_card());
        args.extend(["--out".to_string(), dir.join("out").display().to_string()]);
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("out").join("orca-01.js")).unwrap();

        // When the script runs, and the drawn card is then made 100 wider
        let ran = run_then(&draw, &dir, "const card = canvas.figma.root.children[0].children[0].children[0]; then = { label: card.children[1].width }; card.resize(400, 62);");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the script says one frame is auto-laid-out and none had to stay placed
        assert_eq!(ran[0]["arranged"], json!({ "frames": 1, "placed": [], "unlike": [], "off": 0 }));
        // And the card is a horizontal auto-layout with the capture's gap and padding, its boxes where they were drawn
        let drawn = &ran[2][0]["children"][0]["children"][0];
        assert_eq!((&drawn["layoutMode"], &drawn["itemSpacing"], &drawn["paddingLeft"], &drawn["paddingTop"], &drawn["counterAxisAlignItems"]), (&json!("HORIZONTAL"), &json!(8), &json!(16), &json!(12), &json!("CENTER")), "{drawn}");
        let (icon, label) = (&drawn["children"][0], &drawn["children"][1]);
        assert_eq!((&icon["x"], &icon["y"], &label["x"], &label["y"], &ran[1]["label"]), (&json!(17), &json!(21), &json!(45), &json!(13), &json!(238)), "{drawn}");
        // And the wider card gave the 100 to the label, the icon keeping its size
        assert_eq!((&label["width"], &icon["width"], &drawn["width"]), (&json!(338), &json!(20), &json!(400)), "{drawn}");
    }

    #[test]
    fn given_a_captured_button_when_its_label_is_made_longer_then_the_button_widens_and_the_label_is_a_property_of_its_set() {
        // Given a button whose label is centred in a span centred in a pill
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-grows-{}", std::process::id()));
        let label = json!({ "type": "text", "name": "Go", "x": 10, "y": 8, "width": 80, "height": 18, "characters": "Go", "lines": 1, "align": "center",
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 16, "weight": 600 } });
        let span = painted("span", [10.0, 8.0, 80.0, 18.0], json!({ "children": [label] }));
        let pill = painted("button", [0.0, 0.0, 100.0, 34.0], json!({ "fill": { "hex": "#1c1c1e", "alpha": 1 }, "children": [span] }));
        let mut args = card(&dir, painted("ShowcaseSpecimen", [0.0, 0.0, 100.0, 34.0], json!({ "children": [pill] })));
        args.extend(["--out".to_string(), dir.join("out").display().to_string()]);
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("out").join("orca-01.js")).unwrap();

        // When the script runs, and the label is then given six characters for its two
        let ran = run_then(&draw, &dir, "const component = canvas.figma.root.children[0].children[0].children[0]; const chain = [component]; while (chain.at(-1).type !== 'TEXT') chain.push(chain.at(-1).children[0]); chain.at(-1).characters = 'Go now'; for (const frame of chain.slice(0, -1).reverse()) frame.itemSpacing = 0; const hugged = chain.map((node) => node.width); component.counterAxisSizingMode = 'FIXED'; component.resize(300, component.height); then = [hugged, chain[1].width];");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then no variant is left unable to grow, and every box around the label took the 32 it gained
        assert_eq!(ran[0]["stiff"], json!([]), "{}", ran[0]);
        assert_eq!(ran[1][0], json!([132, 132, 112, 48]), "{}", ran[2]);
        // And the pill of a variant made full width is as wide as it
        assert_eq!(ran[1][1], json!(300), "{}", ran[2]);
        // And the set offers the label as a text property that the label takes its text from
        let set = &ran[2][0]["children"][0];
        let (id, property) = set["componentPropertyDefinitions"].as_object().unwrap().iter().next().unwrap();
        assert_eq!(property, &json!({ "type": "TEXT", "defaultValue": "Go" }));
        assert_eq!(set["children"][0]["children"][0]["children"][0]["children"][0]["componentPropertyReferences"], json!({ "characters": id }));
    }

    #[test]
    fn given_a_label_on_a_line_taller_than_its_inline_box_when_its_script_runs_then_the_boxes_can_grow_with_it() {
        // Given a bubble whose 22 point line stands 2 points above and below the 18 point span around it
        let label = json!({ "type": "text", "name": "Why", "x": 10, "y": 10, "width": 80, "height": 18, "characters": "Why", "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 16, "weight": 400, "lineHeight": 22 } });
        let span = painted("span", [10.0, 10.0, 80.0, 18.0], json!({ "children": [label] }));
        let line = painted("box", [10.0, 8.0, 80.0, 22.0], json!({ "children": [span] }));
        let bubble = painted("bubble", [0.0, 0.0, 100.0, 38.0], json!({ "children": [line] }));

        // When its script runs
        let ran = drawn_card("inline", painted("ShowcaseSpecimen", [0.0, 0.0, 100.0, 38.0], json!({ "children": [bubble] })));

        // Then no box is left stiff
        assert_eq!(ran[0]["stiff"], json!([]), "{}", ran[2]);
    }

    #[test]
    fn given_text_the_page_sets_on_a_taller_line_when_its_script_runs_then_the_text_takes_that_line_and_its_glyphs_stay() {
        // Given a label whose 18 point glyph box stands in the middle of a 24 point line
        let label = json!({ "type": "text", "name": "Go", "x": 10, "y": 8, "width": 80, "height": 18, "characters": "Go", "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 16, "weight": 600, "lineHeight": 24.33 } });
        let line = painted("span", [10.0, 5.0, 80.0, 24.0], json!({ "children": [label] }));

        // When its script runs
        let ran = drawn_card("line", painted("ShowcaseSpecimen", [0.0, 0.0, 100.0, 34.0], json!({ "children": [line] })));

        // Then the text has the page's line, and its box is that line, centred on the glyphs
        let text = &ran[2][0]["children"][0]["children"][0]["children"][0]["children"][0];
        assert_eq!((&text["lineHeight"]["value"], &text["y"], &text["height"]), (&json!(24), &json!(0), &json!(24)), "{text}");
    }

    #[test]
    fn given_a_centred_label_whose_boxes_cannot_follow_its_words_when_its_script_runs_then_it_is_centred_across_the_outer_box() {
        // Given two segments, each a label centred in a line box too short to size itself to
        let segment = |x: f64| {
            let label = json!({ "type": "text", "name": "Go", "x": x + 40.0, "y": 8, "width": 20, "height": 18, "characters": "Go", "lines": 1,
                "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 16, "weight": 600 } });
            let mut held = json!({ "children": [painted("span", [x + 40.0, 10.0, 20.0, 14.0], json!({ "children": [label] }))] });
            // The second is a flex row that keeps 10 points free on either side
            if x > 0.0 {
                held["layout"] = json!({ "direction": "row", "gap": 0, "padding": [0, 10, 0, 10], "justify": "center", "align": "center", "wrap": false });
            }
            painted("segment", [x, 0.0, 100.0, 34.0], held)
        };

        // When its script runs
        let ran = drawn_card("centred", painted("ShowcaseSpecimen", [0.0, 0.0, 200.0, 34.0], json!({ "children": [segment(0.0), segment(100.0)] })));

        // Then each label and its line box span what their segment keeps for them, the words in the middle
        let line = &ran[2][0]["children"][0]["children"][0]["children"][1]["children"][0];
        let text = &line["children"][0];
        assert_eq!((&line["x"], &line["width"], &text["x"], &text["width"], &text["textAlignHorizontal"]), (&json!(10), &json!(80), &json!(0), &json!(80), &json!("CENTER")), "{line}");
        assert_eq!(text["constraints"]["horizontal"], json!("STRETCH"), "{line}");
    }

    #[test]
    fn given_a_card_with_a_marked_box_when_its_script_runs_then_the_box_is_a_slot_the_card_grows_with() {
        // Given a card whose content stands in a box the showcase marked
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-slot-{}", std::process::id()));
        let label = json!({ "type": "text", "name": "Content", "x": 14, "y": 13, "width": 60, "height": 18, "characters": "Content", "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 13, "weight": 400 } });
        let marked = painted("DsSlot", [14.0, 13.0, 172.0, 18.0], json!({ "children": [label] }));
        let surface = painted("surface", [0.0, 0.0, 200.0, 44.0], json!({ "fill": { "hex": "#1c1c1e", "alpha": 1 }, "children": [marked] }));
        let mut args = card(&dir, painted("ShowcaseSpecimen", [0.0, 0.0, 200.0, 44.0], json!({ "children": [surface] })));
        args.extend(["--out".to_string(), dir.join("out").display().to_string()]);
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("out").join("orca-01.js")).unwrap();

        // When the script runs, and content 40 points tall is put in the slot
        let ran = run_then(&draw, &dir, "const component = canvas.figma.root.children[0].children[0].children[0]; const slot = component.findAll((node) => node.type === 'SLOT')[0]; const row = canvas.figma.createRectangle(); slot.appendChild(row); row.resize(100, 40); then = [component.height, slot.children.length];");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the card grew by it and the gap above it, and the set has one slot that the box belongs to
        assert_eq!(ran[0]["stiff"], json!([]), "{}", ran[0]);
        assert_eq!(ran[1], json!([92, 2]), "{}", ran[2]);
        let properties = ran[2][0]["children"][0]["componentPropertyDefinitions"].as_object().unwrap();
        assert_eq!(properties.values().map(|one| &one["type"]).collect::<Vec<_>>(), [&json!("SLOT")], "{properties:?}");
    }

    #[test]
    fn given_a_marked_icon_when_its_script_runs_then_the_icon_is_a_slot_of_its_own_size() {
        // Given a row whose icon stands in a box the showcase marked for it
        let marked = painted("DsIconSlot", [10.0, 8.0, 18.0, 18.0], json!({ "children": [painted("glyph", [10.0, 8.0, 18.0, 18.0], json!({}))] }));

        // When its script runs
        let ran = drawn_card("icon", painted("ShowcaseSpecimen", [0.0, 0.0, 200.0, 34.0], json!({ "children": [marked, painted("after", [40.0, 8.0, 100.0, 18.0], json!({}))] })));

        // Then the box is a slot as large as it was drawn, where it stood, holding the icon
        let slot = &ran[2][0]["children"][0]["children"][0]["children"][0];
        assert_eq!((&slot["type"], &slot["width"], &slot["height"], &slot["children"][0]["name"]), (&json!("SLOT"), &json!(18), &json!(18), &json!("glyph")), "{slot}");
    }

    #[test]
    fn given_a_button_that_draws_one_unmarked_icon_when_its_script_runs_then_the_icon_can_be_swapped_and_two_icons_cannot() {
        // Given a button a skin draws with one icon, and a bar that draws two
        let icon = |x: f64| painted("icon", [x, 8.0, 18.0, 18.0], json!({ "children": [painted("glyph", [x, 8.0, 18.0, 18.0], json!({}))] }));
        let button = painted("button", [0.0, 0.0, 44.0, 34.0], json!({ "children": [icon(13.0)] }));
        let bar = painted("bar", [50.0, 0.0, 100.0, 34.0], json!({ "children": [icon(60.0), icon(100.0)] }));
        let types = |root: Value| drawn_card("one-icon", root)[2][0]["children"][0]["children"][0]["children"][0]["children"].as_array().unwrap().iter().map(|one| one["type"].as_str().unwrap().to_string()).collect::<Vec<_>>();

        // When their scripts run
        let (alone, both) = (types(painted("ShowcaseSpecimen", [0.0, 0.0, 44.0, 34.0], json!({ "children": [button] }))), types(painted("ShowcaseSpecimen", [0.0, 0.0, 200.0, 34.0], json!({ "children": [bar] }))));

        // Then only the button's icon is a slot
        assert_eq!((alone, both), (vec!["SLOT".to_string()], vec!["FRAME".to_string(), "FRAME".to_string()]));
    }

    #[test]
    fn given_a_flex_column_inside_a_placed_box_when_its_script_runs_then_the_column_stays_where_it_was_drawn() {
        // Given a placed card that holds a column, the column's two lines centred in it with a gap of 6
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-arrange-inner-{}", std::process::id()));
        let line = |y: f64| painted("Line", [0.0, y, 200.0, 20.0], json!({}));
        let body = painted("Body", [0.0, 0.0, 200.0, 100.0], json!({ "layout": { "direction": "column", "gap": 6, "padding": [0, 0, 0, 0], "justify": "center", "align": "stretch", "wrap": false }, "children": [line(27.0), line(53.0)] }));
        let mut args = card(&dir, painted("ShowcaseSpecimen", [0.0, 0.0, 200.0, 100.0], json!({ "children": [body] })));
        args.extend(["--out".to_string(), dir.join("out").display().to_string()]);
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("out").join("orca-01.js")).unwrap();

        // When the script runs on a canvas where a frame that hugs for a moment keeps its middle
        let ran = run_then(&draw, &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the column is an auto-layout where it was drawn, its lines where the page had them
        let body = &ran[2][0]["children"][0]["children"][0]["children"][0];
        assert_eq!(ran[0]["arranged"], json!({ "frames": 1, "placed": [], "unlike": [], "off": 0 }));
        assert_eq!((&body["layoutMode"], &body["y"], &body["height"], &body["children"][0]["y"], &body["children"][1]["y"]), (&json!("VERTICAL"), &json!(0), &json!(100), &json!(27), &json!(53)), "{body}");
    }

    /// The card's script written under `dir` and run once on the canvas double: `[the answer, null, the pages as drawn]`.
    fn drawn_card(name: &str, root: Value) -> Value {
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-{name}-{}", std::process::id()));
        let mut args = card(&dir, root);
        args.extend(["--out".to_string(), dir.join("out").display().to_string()]);
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_then(&std::fs::read_to_string(dir.join("out").join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();
        ran
    }

    #[test]
    fn given_a_row_that_centres_a_box_half_a_device_pixel_off_where_it_was_drawn_when_its_script_runs_then_the_row_stays_placed() {
        // Given a row 24 high that centres a 23 high box, so the page has it half a point down, and a mark inside that box
        let row = json!({ "direction": "row", "gap": 6, "padding": [0, 0, 0, 0], "justify": "flex-start", "align": "center", "wrap": false });
        let time = painted("Time", [0.0, 0.5, 34.0, 23.0], json!({ "children": [painted("Mark", [0.0, 4.17, 34.0, 15.33], json!({}))] }));
        let root = painted("ShowcaseSpecimen", [0.0, 0.0, 64.0, 24.0], json!({ "layout": row, "children": [time, painted("Copy", [40.0, 0.0, 24.0, 24.0], json!({}))] }));

        // When the script runs at three device pixels a point: the capture has the box on a whole pixel, the layout would not
        let ran = drawn_card("arrange-pixel", root);

        // Then the row stays placed and is named, and the mark is on the pixel row it was drawn on
        let card = &ran[2][0]["children"][0]["children"][0];
        assert_eq!(ran[0]["arranged"], json!({ "frames": 0, "placed": ["Card/Skin=orca, State=default 0.17"], "unlike": [], "off": 0 }));
        assert_eq!((&card["layoutMode"], &card["children"][0]["y"], &card["children"][0]["children"][0]["y"]), (&json!("NONE"), &json!(0.67), &json!(3.66)), "{card}");
    }

    #[test]
    fn given_a_pill_a_third_of_a_point_wider_than_what_it_holds_when_its_script_runs_then_it_is_an_auto_layout_that_keeps_its_size() {
        // Given a pill whose box ends a device pixel past its padded content
        let row = json!({ "direction": "row", "gap": 0, "padding": [5, 5, 5, 5], "justify": "flex-start", "align": "flex-start", "wrap": false });
        let pill = painted("Pill", [10.0, 10.0, 50.2, 20.0], json!({ "layout": row, "children": [painted("Dot", [15.0, 15.0, 40.0, 10.0], json!({}))] }));

        // When its script runs
        let ran = drawn_card("arrange-hug", painted("ShowcaseSpecimen", [0.0, 0.0, 100.0, 40.0], json!({ "children": [pill] })));

        // Then the pill is an auto-layout as wide as it was drawn, not one that hugs to a narrower box
        let pill = &ran[2][0]["children"][0]["children"][0]["children"][0];
        assert_eq!(ran[0]["arranged"], json!({ "frames": 1, "placed": [], "unlike": [], "off": 0 }));
        assert_eq!((&pill["layoutMode"], &pill["primaryAxisSizingMode"], &pill["width"]), (&json!("HORIZONTAL"), &json!("FIXED"), &json!(50.33)), "{pill}");
    }

    #[test]
    fn given_a_row_whose_box_stands_past_what_its_layout_says_when_its_script_runs_then_the_row_stays_placed_and_is_named() {
        // Given a row with a gap of 8 whose second box stands 12 further right: a margin the capture does not carry
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-placed-{}", std::process::id()));
        let row = painted("ShowcaseSpecimen", [0.0, 0.0, 200.0, 20.0], json!({ "layout": { "direction": "row", "gap": 8, "padding": [0, 0, 0, 0], "justify": "normal", "align": "normal", "wrap": false },
            "children": [painted("First", [0.0, 0.0, 20.0, 20.0], json!({ "alignSelf": "flex-start" })), painted("Second", [40.0, 0.0, 20.0, 20.0], json!({ "alignSelf": "flex-start" }))] }));
        let mut args = card(&dir, row);
        args.extend(["--out".to_string(), dir.join("out").display().to_string()]);
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("out").join("orca-01.js")).unwrap();

        // When the script runs
        let ran = run_then(&draw, &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the row is named as staying placed, with how far the box would have moved
        assert_eq!(ran[0]["arranged"], json!({ "frames": 0, "placed": ["Card/Skin=orca, State=default 12"], "unlike": [], "off": 0 }));
        // And it is no auto-layout, its boxes where the page had them
        let drawn = &ran[2][0]["children"][0]["children"][0];
        assert_eq!((&drawn["layoutMode"], &drawn["children"][0]["x"], &drawn["children"][1]["x"], &drawn["width"]), (&json!("NONE"), &json!(0), &json!(40), &json!(200)), "{drawn}");
    }

    #[test]
    fn given_a_card_drawn_and_recorded_when_the_arranging_script_runs_then_its_auto_layout_is_switched_on_and_nothing_is_redrawn() {
        // Given the card drawn from its capture and recorded so
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-arrange-only-{}", std::process::id()));
        let (named, record) = (card(&dir, row_card()), dir.join("fingerprints.json"));
        let with = |more: &[&str]| -> Vec<String> { named.iter().cloned().chain(more.iter().map(|s| s.to_string())).collect() };
        script(&parse_spec(&with(&["--out", dir.join("draw").to_str().unwrap()]), &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        stale(&parse_spec(&with(&["--fingerprints", record.to_str().unwrap(), "--write"]), &STALE_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("draw").join("orca-01.js")).unwrap();

        // When the arranging script is written, and run on the card after its auto-layout was switched off by hand
        let answer = script(&parse_spec(&with(&["--arrange", "--fingerprints", record.to_str().unwrap(), "--out", dir.join("arrange").to_str().unwrap()]), &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let arrange = std::fs::read_to_string(dir.join("arrange").join("orca-01.js")).unwrap();
        let ran = run_then(&draw, &dir, &format!("const card = canvas.figma.root.children[0].children[0].children[0]; const ids = () => card.children.map((kid) => kid.id).join();\nconst before = ids(); card.layoutMode = 'NONE';\nthen = {{ answer: await (async () => {{ {arrange} }})(), kept: before === ids() }};"));
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the verb says which state it only arranges, and the script carries none of its boxes or paints
        assert_eq!(answer["arranged"], json!(["card.default"]));
        assert!(!arrange.contains("#1c1c1e") && !arrange.contains("\"b\":"), "an arranged state's boxes and paints are not in the script");
        // And the card is an auto-layout again, the same variant with the same layers
        let drawn = &ran[2][0]["children"][0]["children"][0];
        assert_eq!((&ran[1]["answer"]["arranged"]["frames"], &ran[1]["kept"], &drawn["layoutMode"], &drawn["id"]), (&json!(1), &json!(true), &json!("HORIZONTAL"), &ran[0]["sets"][0]["variants"][0]["id"]), "{}", ran[1]);
        assert_eq!(ran[1]["answer"]["sets"][0]["variants"][0]["created"], false);
    }

    #[test]
    fn given_a_set_whose_backdrop_follows_a_colour_pair_when_the_arranging_script_runs_then_the_backdrop_is_left_as_it_was() {
        // Given a card drawn on its skin's backdrop and recorded so, the backdrop then pointed at a colour pair as a draw in both schemes does
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-arrange-backdrop-{}", std::process::id()));
        let (named, record) = (card(&dir, row_card()), dir.join("fingerprints.json"));
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": { "hex": "#0a0a0a", "alpha": 1 }, "root": row_card() });
        std::fs::write(dir.join("layers").join("card.default.json"), capture.to_string()).unwrap();
        let with = |more: &[&str]| -> Vec<String> { named.iter().cloned().chain(more.iter().map(|s| s.to_string())).collect() };
        script(&parse_spec(&with(&["--out", dir.join("draw").to_str().unwrap()]), &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        stale(&parse_spec(&with(&["--fingerprints", record.to_str().unwrap(), "--write"]), &STALE_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(dir.join("draw").join("orca-01.js")).unwrap();
        script(&parse_spec(&with(&["--arrange", "--fingerprints", record.to_str().unwrap(), "--out", dir.join("arrange").to_str().unwrap()]), &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let arrange = std::fs::read_to_string(dir.join("arrange").join("orca-01.js")).unwrap();

        // When the arranging script runs
        let ran = run_then(&draw, &dir, &format!("const backdrop = (await figma.variables.getLocalVariablesAsync()).find((one) => one.name === 'backdrop'); const mode = Object.keys(backdrop.valuesByMode)[0];\nbackdrop.setValueForMode(mode, {{ type: 'VARIABLE_ALIAS', id: 'VariableID:pair' }});\nawait (async () => {{ {arrange} }})();\nthen = {{ value: backdrop.valuesByMode[mode], id: backdrop.id }};"));
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the backdrop still follows the pair, and the set still stands on the backdrop
        assert_eq!(ran[1]["value"], json!({ "type": "VARIABLE_ALIAS", "id": "VariableID:pair" }));
        assert_eq!(ran[2][0]["children"][0]["fills"][0]["boundVariables"]["color"], json!({ "type": "VARIABLE_ALIAS", "id": ran[1]["id"] }));
    }

    #[test]
    fn given_a_state_captured_in_two_skins_when_each_skin_is_drawn_then_the_set_stands_on_one_backdrop_variable_with_a_value_per_skin() {
        // Given one state of one item, captured in two skins that stand on different backdrops
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-backdrop-{}", std::process::id()));
        let drawn_by = |skin: &str, backdrop: &str| {
            let (layers, out) = (dir.join(skin).join("layers"), dir.join(skin).join("out"));
            std::fs::create_dir_all(&layers).unwrap();
            let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": { "hex": backdrop, "alpha": 1 }, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 40, "height": 24 } });
            std::fs::write(layers.join("icon.default.json"), capture.to_string()).unwrap();
            let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", skin, "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
            script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
            std::fs::read_to_string(out.join(format!("{skin}-01.js"))).unwrap()
        };
        let (orca, rn) = (drawn_by("orca", "#0a0a0a"), drawn_by("rn", "#050505"));

        // When orca is drawn, then rn, then orca again
        let ran = run_twice(&orca, &dir, &format!("await (async () => {{ {rn} }})()"));
        std::fs::remove_dir_all(&dir).unwrap();

        // Then one Skin collection holds a mode per skin, each with the skin's name and its backdrop
        let (set, skins) = (&ran[2][0]["children"][0], &ran[3][0]);
        assert_eq!((&skins["name"], &skins["modes"], ran[3].as_array().unwrap().len()), (&json!("Skin"), &json!(["orca", "rn"]), 1), "{}", ran[3]);
        let shade = |n: f64| json!({ "r": n / 255.0, "g": n / 255.0, "b": n / 255.0, "a": 1 });
        let held = |name: &str| skins["variables"].as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap_or_default();
        assert_eq!(held("backdrop")["values"], json!({ "orca": shade(10.0), "rn": shade(5.0) }));
        assert_eq!(held("skin")["values"], json!({ "orca": "orca", "rn": "rn" }));
        // And the set, with a variant of each skin, has its fill bound to that backdrop: the skin drawn last does not decide it
        assert_eq!(set["children"].as_array().unwrap().len(), 2, "{set}");
        assert_eq!(set["fills"][0]["boundVariables"]["color"], json!({ "type": "VARIABLE_ALIAS", "id": held("backdrop")["id"] }));
    }

    #[test]
    fn given_a_state_captured_dark_and_light_when_its_script_runs_then_each_paint_follows_a_colour_valued_in_both_modes() {
        // Given a badge with a border, a label and an icon, and the swatch that names its fill, captured dark and light
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-scheme-{}", std::process::id()));
        let captured = |scheme: &str, fill: &str, line: &str, ink: &str, drawn: &str, backdrop: &str| {
            let layers = dir.join(scheme);
            std::fs::create_dir_all(&layers).unwrap();
            let side = json!({ "width": 1, "color": { "hex": line, "alpha": 0.5 } });
            let capture = |root: Value| json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": { "hex": backdrop, "alpha": 1 }, "root": root }).to_string();
            let badge = json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 60, "height": 24, "fill": { "hex": fill, "alpha": 1 },
                "border": { "top": side, "right": side, "bottom": side, "left": side }, "children": [
                    { "type": "text", "name": "New", "x": 4, "y": 4, "width": 30, "height": 16, "characters": "New", "lines": 1, "fill": { "hex": ink, "alpha": 1 }, "font": { "size": 13, "weight": 400 } },
                    { "type": "svg", "name": "svg", "x": 40, "y": 4, "width": 16, "height": 16, "svg": format!("<svg width=\"16\" height=\"16\" fill=\"none\" stroke=\"{drawn}\"><path fill=\"none\" stroke=\"{drawn}\" d=\"M5 5\"/></svg>") }] });
            let swatches = json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 40, "height": 40, "children": [
                { "type": "frame", "name": "Color-colors.bgRaised", "x": 0, "y": 0, "width": 40, "height": 40, "fill": { "hex": fill, "alpha": 1 } }] });
            std::fs::write(layers.join("badge.default.json"), capture(badge)).unwrap();
            std::fs::write(layers.join("colors.theme.json"), capture(swatches)).unwrap();
            layers
        };
        let dark = captured("dark", "#1c1c1e", "#ffffff", "#f5f5f7", "rgb(255, 255, 255)", "#0a0a0b");
        let light = captured("light", "#ffffff", "#000000", "#171719", "rgb(23, 23, 25)", "#f2f2f7");
        // When the script is written from both and run twice
        let out = dir.join("out");
        let args: Vec<String> = ["--layers", dark.to_str().unwrap(), "--light", light.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let answer = script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the file holds one Scheme collection with a Dark and a Light mode, and a colour of the skin for each pair
        let collection = |name: &str| ran[3].as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap_or_default();
        let scheme = collection("Scheme");
        let held = |name: &str| scheme["variables"].as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap_or_default();
        // A whole number reads back from the canvas as an integer.
        let part = |v: f64| if v.fract() == 0.0 { json!(v as i64) } else { json!(v) };
        let shade = |n: f64, a: f64| json!({ "r": part(n / 255.0), "g": part(n / 255.0), "b": part(n / 255.0), "a": part(a) });
        assert_eq!(answer["colours"], json!(["colors/bgRaised", "unnamed/0a0a0b_f2f2f7", "unnamed/f5f5f7_171719", "unnamed/ffffff-50_000000-50", "unnamed/ffffff_171719"]));
        assert_eq!((&scheme["modes"], scheme["variables"].as_array().unwrap().len()), (&json!(["Dark", "Light"]), 5), "the second run adds nothing: {scheme}");
        assert_eq!(held("orca/colors/bgRaised")["values"], json!({ "Dark": { "r": 28.0 / 255.0, "g": 28.0 / 255.0, "b": 30.0 / 255.0, "a": 1 }, "Light": shade(255.0, 1.0) }));
        assert_eq!(held("orca/unnamed/ffffff-50_000000-50")["values"], json!({ "Dark": shade(255.0, 0.5), "Light": shade(0.0, 0.5) }));

        // And each paint is bound to its colour and drawn at that colour's alpha: the fill, the half-strength border, the label and the icon's line
        let badge = ran[2][0]["children"].as_array().unwrap().iter().find(|set| set["name"] == "Badge").cloned().unwrap_or_default()["children"][0].clone();
        let bound = |paint: &Value| (paint["boundVariables"]["color"]["id"].clone(), paint["opacity"].clone());
        assert_eq!(bound(&badge["fills"][0]), (held("orca/colors/bgRaised")["id"].clone(), json!(1)));
        assert_eq!(bound(&badge["strokes"][0]), (held("orca/unnamed/ffffff-50_000000-50")["id"].clone(), json!(0.5)));
        assert_eq!(bound(&badge["children"][0]["fills"][0]), (held("orca/unnamed/f5f5f7_171719")["id"].clone(), json!(1)));
        assert_eq!(bound(&badge["children"][1]["children"][0]["strokes"][0]), (held("orca/unnamed/ffffff_171719")["id"].clone(), json!(1)));
        // while the white fill the canvas keeps switched off on an icon's frame stays off, though the line is white too
        let off = &badge["children"][1]["fills"][0];
        assert_eq!((&off["visible"], &off["boundVariables"]), (&json!(false), &Value::Null), "{off}");

        // And the skin's backdrop is the pair's colour, so a set follows the mode it stands in
        let backdrop = collection("Skin")["variables"].as_array().unwrap().iter().find(|one| one["name"] == "backdrop").cloned().unwrap_or_default();
        assert_eq!(backdrop["values"], json!({ "orca": { "type": "VARIABLE_ALIAS", "id": held("orca/unnamed/0a0a0b_f2f2f7")["id"] } }));
    }

    #[test]
    fn given_a_state_drawn_as_recorded_when_the_binding_script_runs_then_its_paints_are_bound_and_nothing_is_redrawn() {
        // Given a badge captured dark and light, drawn from the dark capture and recorded so, and a swatch never drawn
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-bind-{}", std::process::id()));
        let captured = |scheme: &str, fill: &str, ink: &str, with_swatch: bool| {
            let layers = dir.join(scheme);
            std::fs::create_dir_all(&layers).unwrap();
            let capture = |root: Value| json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": root }).to_string();
            let badge = json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 60, "height": 24, "fill": { "hex": fill, "alpha": 1 }, "children": [
                { "type": "text", "name": "New", "x": 4, "y": 4, "width": 30, "height": 16, "characters": "New", "lines": 1, "fill": { "hex": ink, "alpha": 1 }, "font": { "size": 13, "weight": 400 } }] });
            let swatch = json!({ "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 40, "height": 40, "children": [
                { "type": "frame", "name": "Color-colors.bgRaised", "x": 0, "y": 0, "width": 40, "height": 40, "fill": { "hex": fill, "alpha": 1 } }] });
            std::fs::write(layers.join("badge.default.json"), capture(badge)).unwrap();
            if with_swatch {
                std::fs::write(layers.join("colors.theme.json"), capture(swatch)).unwrap();
            }
            layers
        };
        let args = |list: &[&str]| -> Vec<String> { list.iter().map(|s| s.to_string()).collect() };
        let (first, record, out) = (captured("first", "#1c1c1e", "#f5f5f7", false), dir.join("fingerprints.json"), dir.join("out"));
        script(&parse_spec(&args(&["--layers", first.to_str().unwrap(), "--skin", "orca", "--out", out.join("draw").to_str().unwrap()]), &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        stale(&parse_spec(&args(&["--layers", first.to_str().unwrap(), "--skin", "orca", "--fingerprints", record.to_str().unwrap(), "--write"]), &STALE_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let draw = std::fs::read_to_string(out.join("draw").join("orca-01.js")).unwrap();
        let (dark, light) = (captured("dark", "#1c1c1e", "#f5f5f7", true), captured("light", "#ffffff", "#171719", true));

        // When the binding script is written from both captures, and run before the badge is drawn and after
        let asked = args(&["--layers", dark.to_str().unwrap(), "--light", light.to_str().unwrap(), "--bind", "--fingerprints", record.to_str().unwrap(), "--skin", "orca", "--out", out.join("bind").to_str().unwrap()]);
        let answer = script(&parse_spec(&asked, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let bind = std::fs::read_to_string(out.join("bind").join("orca-01.js")).unwrap();
        let ran = run_twice(&bind, &dir, &format!("await (async () => {{ {draw} }})()"));
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the script says which state it only binds, and carries no text or box of it
        assert_eq!(answer["bound"], json!(["badge.default"]));
        assert!(!bind.contains("\"New\""), "a bound state's layers are not in the script");

        // And run on a file without the badge it names it, drawing only the swatch nobody recorded
        assert_eq!(ran[0]["unbound"], json!(["Badge/Skin=orca, State=default"]));
        assert_eq!(ran[0]["sets"].as_array().unwrap().iter().map(|set| (set["name"].clone(), set["created"].clone())).collect::<Vec<_>>(), [(json!("Colors"), json!(true))]);

        // And run on the file with the badge, the badge keeps its layers and each paint follows its pair's colour
        let sets = ran[2][0]["children"].as_array().unwrap();
        let badge = sets.iter().find(|set| set["name"] == "Badge").cloned().unwrap_or_default()["children"][0].clone();
        let scheme = ran[3].as_array().unwrap().iter().find(|one| one["name"] == "Scheme").cloned().unwrap_or_default();
        let held = |name: &str| scheme["variables"].as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap_or_default()["id"].clone();
        assert_eq!(ran[1]["unbound"], json!([]));
        assert_eq!((&badge["width"], &badge["children"][0]["characters"], sets.len()), (&json!(60), &json!("New"), 2));
        assert_eq!(badge["fills"][0]["boundVariables"]["color"]["id"], held("orca/colors/bgRaised"));
        assert_eq!(badge["children"][0]["fills"][0]["boundVariables"]["color"]["id"], held("orca/unnamed/f5f5f7_171719"));
    }

    #[test]
    fn given_two_captured_states_when_their_script_runs_twice_then_the_set_is_drawn_once_and_redrawn_in_place() {
        // Given two states of one item: a bordered pill with an icon, and the same with a centred label
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-script-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let side = json!({ "width": 1, "color": { "hex": "#242426", "alpha": 1 } });
        let pill = |children: Value| json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": { "hex": "#0a0a0b", "alpha": 1 }, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 120, "height": 42, "layout": { "direction": "row", "padding": [4, 10, 4, 10] }, "children": [
                { "type": "frame", "name": "div", "x": 10, "y": 4, "width": 100, "height": 34, "fill": { "hex": "#1c1c1e", "alpha": 1 }, "radius": [17, 17, 17, 17], "clip": true,
                  "border": { "top": side, "right": side, "bottom": side, "left": side }, "children": children }] } });
        let icon = json!({ "type": "svg", "name": "svg", "x": 20, "y": 12, "width": 18, "height": 18, "svg": "<svg width=\"18\" height=\"18\"><path d=\"M1 1\"/></svg>" });
        let label = json!({ "type": "text", "name": "Go", "x": 40, "y": 12, "width": 60, "height": 18, "characters": "Go", "lines": 1, "align": "center",
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "size": 16, "weight": 600 } });
        std::fs::write(layers.join("search-pill.empty.json"), pill(json!([icon])).to_string()).unwrap();
        std::fs::write(layers.join("search-pill.filled.json"), pill(json!([icon, label])).to_string()).unwrap();

        // When the script is written and run twice on one canvas
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let answer = script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let text = std::fs::read_to_string(out.join("orca-01.js")).unwrap();
        let ran = run_twice(&text, &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then one script carries both states, under the connector's limit
        assert_eq!(answer["scripts"].as_array().unwrap().len(), 1, "{answer}");
        assert_eq!((&answer["states"], &answer["scripts"][0]["sets"]), (&json!(2), &json!(["SearchPill"])));
        assert!(text.chars().count() < FigmaCanvas::new(Place::default()).longest() && !text.contains("interface "), "types are gone and it fits");

        // And the first run draws one set on the named page, on the capture's backdrop, a variant per state
        let (first, second, page) = (&ran[0], &ran[1], &ran[2][0]);
        let set = &page["children"][0];
        assert_eq!((&page["name"], &set["type"], &set["name"]), (&json!("Components"), &json!("COMPONENT_SET"), &json!("SearchPill")));
        assert_eq!(set["fills"][0]["color"], json!({ "r": 10.0 / 255.0, "g": 10.0 / 255.0, "b": 11.0 / 255.0 }));
        let names: Vec<&str> = set["children"].as_array().unwrap().iter().map(|v| v["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Skin=orca, State=empty", "Skin=orca, State=filled"]);

        // And each layer sits relative to its parent with its paint: the pill, the icon in it, the label centred in its box
        let pill = &set["children"][1]["children"][0];
        assert_eq!((&pill["x"], &pill["y"], &pill["width"], &pill["height"]), (&json!(10), &json!(4), &json!(100), &json!(34)));
        assert_eq!((&pill["topLeftRadius"], &pill["strokeTopWeight"], &pill["clipsContent"]), (&json!(17), &json!(1), &json!(true)));
        assert_eq!((&pill["children"][0]["x"], &pill["children"][0]["width"]), (&json!(10), &json!(18)));
        assert_eq!(pill["constraints"], json!({ "horizontal": "STRETCH", "vertical": "STRETCH" }), "it fills its parent inside the padding, so it follows a resize");
        assert_eq!(pill["children"][0]["constraints"], json!({ "horizontal": "MIN", "vertical": "CENTER" }));
        let label = &pill["children"][1];
        assert_eq!((&label["characters"], &label["fontName"]["style"], &label["x"]), (&json!("Go"), &json!("Semi Bold"), &json!(52)), "30 in, plus half the 44 its box has to spare");
        assert_eq!(first["texts"][0], json!({ "variant": "SearchPill/Skin=orca, State=filled", "text": "Go", "web": 60, "figma": 16 }));

        // And the second run keeps the same set and variants, redrawn rather than added to
        assert_eq!((&first["sets"][0]["created"], &second["sets"][0]["created"]), (&json!(true), &json!(false)));
        assert_eq!(first["sets"][0]["id"], second["sets"][0]["id"]);
        assert_eq!(first["sets"][0]["variants"][1]["id"], second["sets"][0]["variants"][1]["id"]);
        assert_eq!(second["sets"][0]["variants"][1]["created"], json!(false));
        assert_eq!((ran[2].as_array().unwrap().len(), page["children"].as_array().unwrap().len(), pill["children"].as_array().unwrap().len()), (1, 1, 2));
    }

    #[test]
    fn given_states_set_in_the_system_font_when_their_script_runs_then_the_text_is_sf_pro_spaced_as_the_system_spaces_it() {
        // Given a state whose two texts the page set in the system font, at 16 px and at 18 px
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-font-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let text = |y: u32, size: u32| json!({ "type": "text", "name": "Go", "x": 0, "y": y, "width": 60, "height": 20, "characters": "Go", "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "family": "-apple-system", "size": size, "weight": 600 } });
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 60, "height": 40, "children": [text(0, 16), text(20, 18)] } });
        std::fs::write(layers.join("placed-text.default.json"), capture.to_string()).unwrap();

        // When the script is written with no font named, and run
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let answer = script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the texts are SF Pro, in its own name for the weight
        let texts = &ran[2][0]["children"][0]["children"][0]["children"];
        assert_eq!(answer["font"], json!("SF Pro"));
        assert_eq!(texts[0]["fontName"], json!({ "family": "SF Pro", "style": "Semibold" }));

        // And each is spaced by the system's table for its size: 16 px is in it, 18 px lies a third of the way from 17 to 20
        assert_eq!(texts[0]["letterSpacing"], json!({ "unit": "PIXELS", "value": -40.0 * 16.0 / 2048.0 }));
        assert_eq!(texts[1]["letterSpacing"], json!({ "unit": "PIXELS", "value": -50.0 * 18.0 / 2048.0 }));
        assert_eq!(ran[0]["texts"][0]["figma"], json!(15.38), "two characters, each 8 wide less 0.3125");
    }

    #[test]
    fn given_a_title_a_hair_over_a_whole_point_that_the_canvas_sets_narrower_when_its_script_runs_then_its_box_reaches_the_pages_next_point() {
        // Given a title in the system font at 16 px that the page measured 30.09 px wide, and one it measured 60 px wide
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-point-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let text = |y: u32, width: f64| json!({ "type": "text", "name": "Runs", "x": 0, "y": y, "width": width, "height": 20, "characters": "Runs", "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "family": "-apple-system", "size": 16, "weight": 600 } });
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 60, "height": 40, "children": [text(0, 30.09), text(20, 60.0)] } });
        std::fs::write(layers.join("card-header.title.json"), capture.to_string()).unwrap();

        // When the script is written and run on a canvas that sets the four letters 30.75 wide
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the first title is 31 wide, the whole point its 30.09 px reach though its box on whole pixels is 30 wide,
        // its letters let out by the 0.25 between them
        let texts = &ran[2][0]["children"][0]["children"][0]["children"];
        let table = -40.0 * 16.0 / 2048.0;
        assert_eq!(texts[0]["width"], json!(31), "{texts}");
        assert!((texts[0]["letterSpacing"]["value"].as_f64().unwrap() - (table + 0.25 / 4.0)).abs() < 1e-9, "{texts}");

        // And the second, 29 points narrower than the page's, keeps the system's spacing: that gap is a difference to report
        assert_eq!(texts[1]["letterSpacing"], json!({ "unit": "PIXELS", "value": table }));
        assert_eq!(ran[0]["texts"][1], json!({ "variant": "CardHeader/Skin=orca, State=title", "text": "Runs", "web": 60, "figma": 30.75 }), "{}", ran[0]);
    }

    #[test]
    fn given_a_chart_band_drawn_faint_when_its_script_runs_then_the_band_follows_its_colour_and_stays_faint() {
        // Given a chart whose band is the line's blue at an eighth of its strength, captured dark and light
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-band-{}", std::process::id()));
        let captured = |scheme: &str, blue: &str| {
            let layers = dir.join(scheme);
            std::fs::create_dir_all(&layers).unwrap();
            let chart = format!("<svg width=\"100\" height=\"40\" fill=\"none\"><path fill=\"{blue}\" fill-opacity=\"0.12\" stroke=\"none\" d=\"M0 0L100 0L100 10L0 10Z\"/><path fill=\"none\" stroke=\"{blue}\" d=\"M0 20L100 5\"/></svg>");
            let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": { "hex": "#0a0a0b", "alpha": 1 }, "root": {
                "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 100, "height": 40, "children": [
                    { "type": "svg", "name": "svg", "x": 0, "y": 0, "width": 100, "height": 40, "svg": chart }] } });
            std::fs::write(layers.join("line-chart.band.json"), capture.to_string()).unwrap();
            layers
        };
        let (dark, light) = (captured("dark", "rgb(10, 132, 255)"), captured("light", "rgb(0, 122, 255)"));

        // When the script is written from both and run twice
        let out = dir.join("out");
        let args: Vec<String> = ["--layers", dark.to_str().unwrap(), "--light", light.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the band and the line follow the one blue, the band faded as a layer since its paint follows the blue's alpha
        let shapes = &ran[2][0]["children"][0]["children"][0]["children"][0]["children"];
        let (band, line) = (&shapes[0]["fills"][0], &shapes[1]["strokes"][0]);
        assert_eq!(band["boundVariables"]["color"]["id"], line["boundVariables"]["color"]["id"], "{shapes}");
        assert_eq!((&band["opacity"], &line["opacity"]), (&json!(1), &json!(1)), "{shapes}");
        assert_eq!((&shapes[0]["opacity"], shapes[1]["opacity"].as_f64().unwrap_or(1.0)), (&json!(0.12), 1.0), "{shapes}");
        assert_eq!(ran[0]["uneven"], json!([]), "{}", ran[0]);
    }

    #[test]
    fn given_a_caption_the_page_spaces_out_when_its_script_runs_then_the_canvas_spaces_it_by_as_much_more() {
        // Given two captions at 12 px, one the page spaces out by half a pixel a letter
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-spaced-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let text = |y: u32, spacing: f64| json!({ "type": "text", "name": "TESTS", "x": 0, "y": y, "width": 60, "height": 17, "characters": "TESTS", "lines": 1,
            "fill": { "hex": "#8e8e93", "alpha": 1 }, "font": { "family": "system-ui", "size": 12, "weight": 400, "letterSpacing": spacing } });
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 60, "height": 40, "children": [text(0, 0.0), text(20, 0.5)] } });
        std::fs::write(layers.join("stat-tile.default.json"), capture.to_string()).unwrap();

        // When the script is written and run
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the spaced caption holds half a pixel more between its letters than the font's own spacing
        let texts = &ran[2][0]["children"][0]["children"][0]["children"];
        let spacing = |at: usize| texts[at]["letterSpacing"]["value"].as_f64().unwrap();
        assert!((spacing(1) - spacing(0) - 0.5).abs() < 1e-9, "{texts}");
    }

    #[test]
    fn given_a_text_area_that_holds_two_lines_when_its_script_runs_then_the_text_keeps_the_areas_box_at_one_lines_height() {
        // Given a text area 44 px tall whose one line of text was captured with the area's box and the two lines it holds
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-area-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 200, "height": 44, "children": [
                { "type": "text", "name": "Ship it", "x": 0, "y": 0, "width": 200, "height": 44, "characters": "Ship it", "lines": 2, "field": true,
                  "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "family": "-apple-system", "size": 16, "weight": 400 } }] } });
        std::fs::write(layers.join("composer.draft.json"), capture.to_string()).unwrap();

        // When the script is written and run
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the text is 200 by 44 as the area is, set on lines 22 px high, and its box does not follow its words
        let text = &ran[2][0]["children"][0]["children"][0]["children"][0];
        assert_eq!((&text["width"], &text["height"], &text["textAutoResize"]), (&json!(200), &json!(44), &json!("NONE")), "{text}");
        assert_eq!(text["lineHeight"], json!({ "unit": "PIXELS", "value": 22 }));
    }

    #[test]
    fn given_a_title_the_page_cuts_off_when_its_script_runs_then_it_ends_in_an_ellipsis_at_the_pages_width() {
        // Given a title of 14 letters captured in the 72 points a header leaves it, cut off
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-cut-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 200, "height": 21, "children": [
                { "type": "text", "name": "Graph problems", "x": 0, "y": 0, "width": 72, "height": 21, "characters": "Graph problems", "lines": 1, "truncated": true,
                  "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "family": "-apple-system", "size": 18, "weight": 600 } }] } });
        std::fs::write(layers.join("menu-screen-header.two-groups.json"), capture.to_string()).unwrap();

        // When the script is written and run
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the text says the whole title in a box of 72 points, and the canvas ends it as the page does
        let text = &ran[2][0]["children"][0]["children"][0]["children"][0];
        assert_eq!((&text["characters"], &text["width"], &text["textTruncation"]), (&json!("Graph problems"), &json!(72), &json!("ENDING")), "{text}");
    }

    #[test]
    fn given_a_tab_underlined_in_another_colour_and_a_time_in_tabular_numerals_when_the_script_runs_then_each_is_drawn_with_what_the_canvas_has() {
        // Given a filled tab with a grey right edge and a light underline, and a time 35 px wide in tabular numerals
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-edges-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let side = |hex: &str, width: u32| json!({ "width": width, "color": { "hex": hex, "alpha": 1 } });
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 200, "height": 64, "children": [
                { "type": "frame", "name": "tab", "x": 0, "y": 0, "width": 200, "height": 44, "fill": { "hex": "#262626", "alpha": 1 },
                  "border": { "top": null, "right": side("#333333", 1), "bottom": side("#ffffff", 2), "left": null } },
                { "type": "text", "name": "09:41", "x": 0, "y": 46, "width": 35, "height": 15, "characters": "09:41", "lines": 1,
                  "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "family": "-apple-system", "size": 12, "weight": 400, "tabular": true } }] } });
        std::fs::write(layers.join("session-header.connected.json"), capture.to_string()).unwrap();

        // When the script is written and run
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the tab's one stroke is the right edge's, and the underline, which a stroke cannot colour apart, is an inner shadow 2 px up
        let drawn = &ran[2][0]["children"][0]["children"][0]["children"];
        let tab = &drawn[0];
        assert_eq!((&tab["strokeRightWeight"], &tab["strokeBottomWeight"]), (&json!(1), &json!(0)), "{tab}");
        assert_eq!(tab["strokes"][0]["color"], json!({ "r": 0.2, "g": 0.2, "b": 0.2 }));
        assert_eq!(tab["effects"], json!([{ "type": "INNER_SHADOW", "color": { "r": 1, "g": 1, "b": 1, "a": 1 }, "offset": { "x": 0, "y": -2 }, "radius": 0, "spread": 0, "visible": true, "blendMode": "NORMAL" }]));

        // And the time, whose figures the canvas cannot set tabular, is spaced out to the 35 px the page gave it: 30 wide by itself
        assert_eq!((&drawn[1]["letterSpacing"], &drawn[1]["width"]), (&json!({ "unit": "PIXELS", "value": 1 }), &json!(35)));
    }

    #[test]
    fn given_a_thumb_that_casts_a_soft_shadow_when_the_script_runs_then_the_canvas_draws_the_shadow_under_it() {
        // Given a white thumb whose shadow falls 1 px below it, 3 px soft and half black
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-shadow-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 40, "height": 20, "children": [
                { "type": "frame", "name": "thumb", "x": 20, "y": 0, "width": 20, "height": 20, "fill": { "hex": "#ffffff", "alpha": 1 },
                  "radius": [10, 10, 10, 10], "shadow": "rgba(0, 0, 0, 0.5) 0px 1px 3px 0px" }] } });
        std::fs::write(layers.join("switch.on.json"), capture.to_string()).unwrap();

        // When the script is written and run
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the thumb carries that shadow, outside its box
        let thumb = &ran[2][0]["children"][0]["children"][0]["children"][0];
        assert_eq!(thumb["effects"], json!([{ "type": "DROP_SHADOW", "color": { "r": 0, "g": 0, "b": 0, "a": 0.5 }, "offset": { "x": 0, "y": 1 }, "radius": 3, "spread": 0, "visible": true, "blendMode": "NORMAL" }]), "{thumb}");
    }

    #[test]
    fn given_code_set_in_a_family_the_canvas_lacks_when_the_script_runs_then_it_is_set_in_the_stand_in_at_the_pages_width_and_the_answer_says_so() {
        // Given a line of code the page set in Menlo, 117.4 px wide, beside a label in the system font
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-family-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let text = |words: &str, y: u32, family: &str| json!({ "type": "text", "name": words, "x": 0, "y": y, "width": 117.4, "height": 18, "characters": words, "lines": 1,
            "fill": { "hex": "#f5f5f7", "alpha": 1 }, "font": { "family": family, "size": 13, "weight": 400 } });
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": {
            "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 117, "height": 40, "children": [text("Ready to review", 0, "Menlo"), text("Ready to review", 20, "-apple-system")] } });
        std::fs::write(layers.join("text.code.json"), capture.to_string()).unwrap();

        // When the script is written and run on a canvas that has no Menlo
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let ran = run_twice(&std::fs::read_to_string(out.join("orca-01.js")).unwrap(), &dir, "");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the code is set in the stand-in and spaced out to the 118 whole points the page's width reaches, the label stays in the canvas's system font
        let drawn = &ran[2][0]["children"][0]["children"][0]["children"];
        assert_eq!((&drawn[0]["fontName"]["family"], &drawn[0]["width"]), (&json!("Roboto Mono"), &json!(118)), "{}", drawn[0]);
        assert_eq!(drawn[1]["fontName"]["family"], json!("SF Pro"));
        // and the answer names the family that was stood in for
        assert_eq!(ran[0]["standIns"], json!({ "Menlo": "Roboto Mono" }));
    }

    #[test]
    fn given_a_set_that_grew_when_the_script_runs_again_then_the_sets_below_it_move_down() {
        // Given two items of one box each, drawn once as two sets
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-stack-{}", std::process::id()));
        let (layers, out) = (dir.join("layers"), dir.join("out"));
        std::fs::create_dir_all(&layers).unwrap();
        let capture = json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": 24, "height": 24 } });
        for item in ["icon", "search-pill"] {
            std::fs::write(layers.join(format!("{item}.default.json")), capture.to_string()).unwrap();
        }
        let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--out", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        script(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let text = std::fs::read_to_string(out.join("orca-01.js")).unwrap();

        // When the first set has grown to 400 tall, as it does when another skin adds variants, and the script runs again
        let ran = run_twice(&text, &dir, "const grown = canvas.figma.root.children[0].children[0]; grown.resize(grown.width, 400)");
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the second set sits one gap below the first, instead of under it
        let sets = ran[2][0]["children"].as_array().unwrap();
        let placed: Vec<(&str, f64, f64)> = sets.iter().map(|set| (set["name"].as_str().unwrap(), set["y"].as_f64().unwrap(), set["height"].as_f64().unwrap())).collect();
        assert_eq!(placed, [("Icon", 0.0, 400.0), ("SearchPill", 464.0, 100.0)]);
    }

    #[test]
    fn given_recorded_fingerprints_when_a_capture_changes_appears_or_goes_then_stale_names_each() {
        // Given two captured states recorded as drawn
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-stale-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let capture = |width: u32| json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": width, "height": 24 } }).to_string();
        std::fs::write(layers.join("icon.default.json"), capture(24)).unwrap();
        std::fs::write(layers.join("icon.filled.json"), capture(24)).unwrap();
        let file = dir.join("fingerprints.json");
        let ask = |write: bool| {
            let mut args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--fingerprints", file.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
            if write {
                args.push("--write".into());
            }
            stale(&parse_spec(&args, &STALE_SPEC).unwrap()).map_err(|f| f.error).unwrap()
        };
        let first = ask(true);
        let unchanged = ask(false);

        // When one state is drawn differently, one is new and one is no longer captured
        std::fs::write(layers.join("icon.default.json"), capture(32)).unwrap();
        std::fs::write(layers.join("badge.default.json"), capture(24)).unwrap();
        std::fs::remove_file(layers.join("icon.filled.json")).unwrap();
        let moved = ask(false);
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the first run records both as new, a second look finds nothing, and the change names each state once
        assert_eq!((&first["new"], &first["stale"], &first["written"]), (&json!(["icon.default", "icon.filled"]), &json!([]), &json!(true)));
        assert_eq!((&unchanged["new"], &unchanged["stale"], &unchanged["gone"]), (&json!([]), &json!([]), &json!([])));
        assert_eq!((&moved["stale"], &moved["new"], &moved["gone"]), (&json!(["icon.default"]), &json!(["badge.default"]), &json!(["icon.filled"])));
        assert_eq!((&stored["threshold"], stored["skins"]["orca"].as_object().unwrap().len()), (&json!(0.01), 2), "a look without --write leaves the record as it was");
    }

    #[test]
    fn given_captures_of_the_light_appearance_when_recorded_as_light_then_the_dark_record_is_left_alone() {
        // Given a skin recorded in dark from one capture
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-stale-light-{}", std::process::id()));
        let layers = dir.join("layers");
        std::fs::create_dir_all(&layers).unwrap();
        let capture = |width: u32| json!({ "screen": { "width": 418, "height": 916, "dpr": 3 }, "backdrop": null, "root": { "type": "frame", "name": "ShowcaseSpecimen", "x": 0, "y": 0, "width": width, "height": 24 } }).to_string();
        std::fs::write(layers.join("icon.default.json"), capture(24)).unwrap();
        let file = dir.join("fingerprints.json");
        let ask = |more: &[&str]| {
            let args: Vec<String> = ["--layers", layers.to_str().unwrap(), "--skin", "orca", "--fingerprints", file.to_str().unwrap()].iter().chain(more).map(|s| s.to_string()).collect();
            stale(&parse_spec(&args, &STALE_SPEC).unwrap())
        };
        ask(&["--write"]).map_err(|f| f.error).unwrap();

        // When a capture that differs is recorded as the light appearance
        std::fs::write(layers.join("icon.default.json"), capture(32)).unwrap();
        let light = ask(&["--scheme", "light", "--write"]).map_err(|f| f.error).unwrap();
        let other = ask(&["--scheme", "sepia"]).map_err(|f| f.error);
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then it is new in light, each appearance holds its own fingerprint, and no third appearance is taken
        assert_eq!((&light["scheme"], &light["new"]), (&json!("light"), &json!(["icon.default"])));
        assert_ne!(stored["skins"]["orca"]["icon.default"], stored["light"]["orca"]["icon.default"], "{stored}");
        assert_eq!(other.unwrap_err(), "--scheme wants light or dark");
    }

    #[test]
    fn given_a_contract_and_showcase_items_when_coverage_is_asked_then_the_members_no_item_shows_and_the_ones_not_drawn_are_listed() {
        // Given a contract of three members and one showcase item that shows two of them
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-coverage-{}", std::process::id()));
        let items = dir.join("items");
        std::fs::create_dir_all(&items).unwrap();
        let contract = dir.join("Skin.ts");
        std::fs::write(&contract, "export interface Other {\n  Hidden: ComponentType<object>;\n}\nexport interface Skin {\n  /** A label. */\n  Badge: ComponentType<BadgeProps>;\n  Chip?: ComponentType<ChipProps>;\n  Spinner: ComponentType<object>;\n}\n").unwrap();
        std::fs::write(items.join("basics.tsx"), "function A() { const skin = useSkin(); return <skin.Badge><skin.Chip /></skin.Badge>; }").unwrap();
        // And a catalog that declares two states of each, with a record that holds both of the badge's in each
        // appearance and the chip's in dark alone
        let catalog = dir.join("catalog.ts");
        std::fs::write(&catalog, "[{ id: 'badge', group: 'basics', title: 'Badge', states: ['default', 'count'] },\n { id: 'chip', group: 'inputs', title: 'Chip', states: ['off', 'on'] }]").unwrap();
        let record = dir.join("fingerprints.json");
        let badge = json!({ "badge.default": "a", "badge.count": "b" });
        std::fs::write(&record, json!({ "skins": { "orca": { "badge.default": "a", "badge.count": "b", "chip.off": "c", "chip.on": "d" } }, "light": { "orca": badge } }).to_string()).unwrap();

        // When coverage is asked
        let args: Vec<String> = ["--contract", contract.to_str().unwrap(), "--showcase", items.to_str().unwrap(), "--catalog", catalog.to_str().unwrap(), "--fingerprints", record.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let answer = coverage(&parse_spec(&args, &COVERAGE_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then the member no item shows is missing, and of the two shown only the one recorded whole is drawn
        assert_eq!(answer, json!({ "members": 3, "shown": 2, "drawn": 1, "missing": ["Spinner"], "undrawn": ["Chip"] }));
    }

    fn structure(p: &Parsed) -> Result<Value, Failure> {
        super::structure(p, &crate::di::Wired)
    }

    /// A file as `wf design script` leaves it for a card with two states and an icon with one, in two skins: the sets
    /// loose on the page `Components`, each variant of its own size, and the collections `Skin` and `Scheme`.
    const DRAWN_LIBRARY: &str = r#"
        const page = figma.createPage(); page.name = 'Components';
        const variant = (skin, state, width, height) => { const one = figma.createComponent(); one.name = `Skin=${skin}, State=${state}`; one.resize(width, height); return one; };
        const drawnSet = (name, variants) => { const set = figma.combineAsVariants(variants, page); set.name = name; return set; };
        drawnSet('Card', [variant('orca', 'default', 120, 40), variant('orca', 'pressed', 140, 40), variant('rn', 'default', 100, 60), variant('rn', 'pressed', 100, 50)]);
        drawnSet('Icon', [variant('orca', 'default', 24, 24), variant('rn', 'default', 24, 24)]);
        const skins = figma.variables.createVariableCollection('Skin'); skins.renameMode(skins.modes[0].modeId, 'orca'); skins.addMode('rn');
        figma.variables.createVariable('backdrop', skins, 'COLOR');
        const schemes = figma.variables.createVariableCollection('Scheme'); schemes.renameMode(schemes.modes[0].modeId, 'Dark'); schemes.addMode('Light');
    "#;

    /// What `program`, with the drawn library on the canvas double, prints.
    fn on_the_drawn_library(dir: &Path, program: &str) -> Value {
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let file = dir.join("run.mjs");
        std::fs::write(&file, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\n{DRAWN_LIBRARY}\n{program}")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let out = wf_kit::proc::capture(&node, &[file.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((out.code, out.timed_out), (0, false), "{}", out.stderr);
        serde_json::from_str(&out.stdout).unwrap()
    }

    /// The structure script of a card with two states and an icon with one in two skins, as `more` asks for it.
    fn card_and_icon(dir: &Path, more: &[&str]) -> Result<(Value, String), Failure> {
        let (layers, out) = (dir.join("layers"), dir.join("structure.js"));
        std::fs::create_dir_all(&layers).unwrap();
        for state in ["card.default", "card.pressed", "icon.default"] {
            std::fs::write(layers.join(format!("{state}.json")), json!({ "root": {} }).to_string()).unwrap();
        }
        let args: Vec<String> = [&["--layers", layers.to_str().unwrap(), "--skins", "orca,rn", "--out", out.to_str().unwrap()], more].concat().iter().map(|s| s.to_string()).collect();
        let wrote = structure(&parse_spec(&args, &STRUCTURE_SPEC).unwrap())?;
        Ok((wrote, std::fs::read_to_string(out).unwrap()))
    }

    #[test]
    fn given_two_drawn_components_when_the_pages_are_laid_out_one_script_at_a_time_then_the_file_is_the_one_a_single_script_makes() {
        // Given the script of the whole file, and one script for each of its pages
        crate::register_help();
        let dir = tempfile::tempdir().unwrap();
        let script = |more: &[&str]| card_and_icon(dir.path(), more).map_err(|f| f.error).unwrap().1;
        let ran = |scripts: &[String]| {
            let runs: String = scripts.iter().map(|one| format!("answers.push(await (async () => {{ {one} }})());\n")).collect();
            on_the_drawn_library(dir.path(), &format!("const answers = [];\n{runs}console.log(JSON.stringify([answers, canvas.pages()], (key, value) => (key === 'id' ? undefined : value)));"))
        };
        let pages = ["Components", "Orca", "RN", "Compare · Dark", "Compare · Light"];

        // When each way runs on a file of its own, the second one followed by a check of two pages
        let whole = ran(&[script(&[])]);
        let mut scripts: Vec<String> = pages.iter().map(|page| script(&["--on", page])).collect();
        scripts.push(script(&["--check", "--on", "Orca, Compare · Light"]));
        let apart = ran(&scripts);

        // Then both files hold the same, and each script answers only for its own pages, as planned
        assert_eq!(whole[1], apart[1]);
        let answered: Vec<(Value, Value)> = apart[0].as_array().unwrap().iter().map(|one| (json!(one["pages"].as_array().unwrap().iter().map(|page| page["name"].clone()).collect::<Vec<_>>()), one["findings"].clone())).collect();
        let mut wanted: Vec<(Value, Value)> = pages.iter().map(|page| (json!([page]), json!([]))).collect();
        wanted.push((json!(["Orca", "Compare · Light"]), json!([])));
        assert_eq!(answered, wanted);
    }

    #[test]
    fn given_a_page_the_plan_does_not_have_when_it_is_asked_for_then_the_answer_names_it_and_the_pages_there_are() {
        // Given a plan with the skins Orca and RN
        crate::register_help();
        let dir = tempfile::tempdir().unwrap();

        // When the page of another skin is asked for
        let refused = card_and_icon(dir.path(), &["--on", "RN,shadcn"]).err().unwrap();

        // Then no script is written, and the answer names that page and the ones the plan has
        assert_eq!(refused.error, r#"--on names shadcn; the pages are ["Components","Orca","RN","Compare · Dark","Compare · Light"]"#);
        assert!(!dir.path().join("structure.js").exists());
    }

    #[test]
    fn given_two_drawn_components_when_the_structure_script_runs_then_every_page_holds_them_as_strict_grids_that_link_to_each_other_and_a_check_names_what_was_changed_after() {
        // Given captures that name a card with two states and an icon with one, and a file that holds both drawn in two skins
        crate::register_help();
        let dir = tempfile::tempdir().unwrap();
        let asked = |more: &[&str]| card_and_icon(dir.path(), more).map_err(|f| f.error).unwrap();

        // When the structure script is written and run twice, a few things are then changed by hand, and the check script runs
        let ((wrote, draw), (_, check)) = (asked(&[]), asked(&["--check"]));
        let changed = r#"
            const on = (page, section) => canvas.figma.root.children.find((one) => one.name === page).children.find((one) => one.name === section);
            on('Components', 'Card').children.find((one) => one.type === 'COMPONENT_SET').children.find((one) => one.name === 'Skin=rn, State=pressed').x += 10;
            on('Orca', 'Card').children.find((one) => one.name === 'Light/default').remove();
            on('Orca', 'Icon').children.find((one) => one.name === 'link:RN').remove();
            const loose = canvas.figma.combineAsVariants([canvas.figma.createComponent()], canvas.figma.root.children[0]); loose.name = 'Chip';
            const old = canvas.figma.createSection(); old.name = 'Old'; canvas.figma.root.children.find((one) => one.name === 'RN').appendChild(old);
        "#;
        let ran = on_the_drawn_library(dir.path(), &format!("const first = await (async () => {{ {draw} }})();\nconst once = canvas.pages();\nconst second = await (async () => {{ {draw} }})();\nconst twice = canvas.pages();\n{changed}\nconst checked = await (async () => {{ {check} }})();\nconsole.log(JSON.stringify([first, once, second, twice, checked]));"));

        // Then the verb says what the script plans: five pages, two components, three rows in 2 + 2 x 2 + 2 x 2 columns
        assert_eq!((&wrote["pages"], &wrote["components"], &wrote["cells"], &wrote["check"]), (&json!(["Components", "Orca", "RN", "Compare · Dark", "Compare · Light"]), &json!(2), &json!(30), &json!(false)));
        // And the first run finds every page as planned
        let counted = |name: &str| json!({ "name": name, "sections": 2, "cells": 6 });
        assert_eq!((&ran[0]["drawn"], &ran[0]["findings"]), (&json!(true), &json!([])), "{}", ran[0]);
        assert_eq!(ran[0]["pages"], json!([counted("Components"), counted("Orca"), counted("RN"), counted("Compare · Dark"), counted("Compare · Light")]));
        // And the card's set stands in its section as a grid: a column a skin as wide as its widest variant, a row a state
        let page = |pages: &Value, name: &str| pages.as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap();
        let child = |of: &Value, name: &str| of["children"].as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap_or_default();
        let card = child(&page(&ran[1], "Components"), "Card");
        let set = child(&card, "Card");
        let stands = |variant: &str| json!([child(&set, variant)["x"], child(&set, variant)["y"]]);
        assert_eq!((&card["type"], &set["type"], &set["width"], &set["height"]), (&json!("SECTION"), &json!("COMPONENT_SET"), &json!(312), &json!(182)), "{card}");
        assert_eq!([stands("Skin=orca, State=default"), stands("Skin=rn, State=default"), stands("Skin=orca, State=pressed"), stands("Skin=rn, State=pressed")], [json!([24, 24]), json!([188, 24]), json!([24, 108]), json!([188, 108])]);
        // And its columns are labelled for a reader, its rows by the state, and its heading links to the card on the skin's page
        let orca_card = child(&page(&ran[1], "Orca"), "Card");
        assert_eq!((&child(&card, "column:Orca")["characters"], &child(&card, "column:RN")["characters"], &child(&card, "row:pressed")["characters"], &child(&card, "heading")["characters"]), (&json!("Orca"), &json!("RN"), &json!("pressed"), &json!("Card")));
        assert_eq!(child(&card, "link:Orca")["hyperlink"], json!({ "type": "NODE", "value": orca_card["id"] }));
        // And on the skin's page a cell is an instance of that skin's variant, standing in the skin's and the appearance's mode
        let cell = child(&orca_card, "Light/pressed");
        assert_eq!((&cell["children"][0]["type"], &cell["children"][0]["name"], &cell["explicitVariableModes"]), (&json!("INSTANCE"), &json!("Skin=orca, State=pressed"), &json!({ "VariableCollectionId:1": "1:0", "VariableCollectionId:2": "2:1" })), "{cell}");
        // And a second run finds the same and leaves no second label behind
        let kids = |pages: &Value| child(&page(pages, "Components"), "Card")["children"].as_array().map(Vec::len);
        assert_eq!((&ran[2]["findings"], kids(&ran[3])), (&json!([]), kids(&ran[1])));
        // And the check lays nothing out and names each change, by page and component
        let found = |page: &str, section: &str, what: &str| json!({ "page": page, "section": section, "what": what });
        assert_eq!(ran[4]["drawn"], json!(false));
        assert_eq!(ran[4]["findings"], json!([
            found("Components", "Chip", "the set stands outside a section"),
            found("Components", "Card", "the column RN is not one line"),
            found("Orca", "Card", "no cell Light/default"),
            found("Orca", "Icon", "no link to RN"),
            found("RN", "Old", "the section is no component of the plan"),
        ]));
    }
}
