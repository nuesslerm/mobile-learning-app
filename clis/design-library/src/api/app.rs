//! `wf design app`, `wf design twins` and `wf design judge`: the app's screens as visits captured them, drawn as pages of a
//! design file, and the two platforms compared, by their elements and by vision models.
use super::Wiring;
use crate::application::compare_app::CompareApp;
use crate::application::draw_app::DrawApp;
use crate::application::judge_app::JudgeApp;
use crate::application::{failed, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Spec};

pub(super) const SPEC: Spec = Spec { values: &["screens", "visits", "skins", "only", "out", "verdicts", "jobs"], ..Spec::NONE };
const USAGE: &str = "wf design app --screens <list> --visits <dir> --out <dir>";
const TWINS_USAGE: &str = "wf design twins --screens <list> --visits <dir> --out <file>";
const JUDGE_USAGE: &str = "wf design judge --screens <list> --visits <dir> --out <file> [--jobs <n>]";
/// Two pairs are six questions at once; the service's one server stops answering at about ten, and nine were too many.
const JOBS: usize = 2;
const SKINS: &str = "tamagui,orca,rn,shadcn";

fn skins(p: &Parsed) -> Vec<&str> {
    p.val("skins").unwrap_or(SKINS).split(',').map(str::trim).filter(|skin| !skin.is_empty()).collect()
}

pub(super) fn twins(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(screens), Some(visits), Some(out)) = (p.val("screens"), p.val("visits"), p.val("out")) else {
        return Err(failed("want --screens <list>, --visits <dir> and --out <file>", TWINS_USAGE));
    };
    wired.app(Path::new(screens), Path::new(visits)).run(CompareApp { skins: &skins(p), only: p.val("only"), out: Path::new(out) })
}

pub(super) fn judge(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(screens), Some(visits), Some(out)) = (p.val("screens"), p.val("visits"), p.val("out")) else {
        return Err(failed("want --screens <list>, --visits <dir> and --out <file>", JUDGE_USAGE));
    };
    let jobs = p.val("jobs").map_or(Ok(JOBS), str::parse).ok().filter(|jobs| *jobs > 0).ok_or_else(|| failed("--jobs wants a number above 0", JUDGE_USAGE))?;
    wired.judging(Path::new(screens), Path::new(visits)).run(JudgeApp { skins: &skins(p), only: p.val("only"), jobs, out: Path::new(out) })
}

pub(super) fn app(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(screens), Some(visits), Some(out)) = (p.val("screens"), p.val("visits"), p.val("out")) else {
        return Err(failed("want --screens <list>, --visits <dir> and --out <dir>", USAGE));
    };
    let skins = skins(p);
    wired.app(Path::new(screens), Path::new(visits)).run(DrawApp { skins: &skins, only: p.val("only"), verdicts: p.val("verdicts").map(Path::new), out: Path::new(out) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use harness_core::golden::{encode, Image};
    use serde_json::json;
    use wf_kit::args::parse_spec;

    /// What Figma makes of an uploaded SVG, as observed: a text layer a text, and a rectangle a picture, each named by its id.
    const UPLOADED: &str = r#"
        const upload = (svg) => {
            const page = canvas.figma.root.children.find((one) => one.name === '.transport');
            for (const [, name, text] of svg.matchAll(/<text id="([^"]+)"[^>]*>([^<]*)<\/text>/g)) {
                const layer = canvas.figma.createText(); layer.name = name; layer.characters = text.replace(/\s+/g, ' '); page.appendChild(layer);
            }
            for (const [, name] of svg.matchAll(/<image id="([^"]+)"/g)) {
                const layer = canvas.figma.createRectangle(); layer.name = name; layer.fills = [{ type: 'IMAGE', scaleMode: 'CROP', imageHash: `hash of ${name}` }]; page.appendChild(layer);
            }
        };
    "#;

    /// The store of two visits: the browser's found a title, a heading of two lines, a mascot and a broken picture on both screens, and the
    /// iPhone did not reach the error.
    fn visited(dir: &Path) {
        let write = |name: &str, of: Value| {
            std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            std::fs::write(dir.join(name), of.to_string()).unwrap();
        };
        let named = |id: &str, state: &str| json!({ "id": id, "route": "/dashboards/ci", "name": format!("/dashboards/ci · {state}") });
        write("list.json", json!({ "schema": "ui-screens/1", "screens": [named("base", "base"), named("error", "error · RunView")],
            "links": [{ "from": "base", "to": "error", "label": "Go back", "selector": { "strategy": "id", "value": "Back" }, "event": "onPress" }, { "from": "error", "to": "base", "label": "Retry", "selector": null, "event": "onBack" }] }));
        let report = |error: Value| json!({ "schema": "ui-targets/1", "screens": [{ "id": "base", "reached": true }, error] });
        write("targets/ios-orca/report.json", report(json!({ "id": "error", "reached": false, "reason": "Retry is not on the screen" })));
        write("targets/browser-orca/report.json", report(json!({ "id": "error", "reached": true })));
        let frame = |width: f64, height: f64| json!({ "x": 0, "y": 0, "width": width, "height": height });
        write("verdicts.json", json!({ "schema": "design-verdicts/1", "pairs": [{ "id": "base", "skin": "orca", "models": ["a", "b", "c"],
            "places": [{ "element": "Back", "agreed": true, "kind": "likely defect", "said": [{ "model": "a", "kind": "likely defect", "difference": "It is missing." }] }, { "element": "screen", "agreed": false, "kind": "platform style", "said": [] }] }] }));
        write("targets/ios-orca/base.json", json!([
            { "type": "XCUIElementTypeApplication", "visible": true, "frame": frame(402.0, 874.0) },
            { "type": "XCUIElementTypeButton", "AXUniqueId": "Back", "AXLabel": "Go back", "visible": true, "frame": frame(44.0, 40.0) },
        ]));
        let font = json!({ "family": "system-ui", "size": 17, "weight": 400 });
        let title = json!({ "type": "text", "name": "Reports", "characters": "Reports", "x": 20, "y": 60, "width": 59.5, "height": 24, "color": { "hex": "#ffffff", "alpha": 1 }, "font": font, "lines": 1 });
        let mascot = json!({ "type": "canvas", "name": "mascot", "x": 380, "y": 300, "width": 60, "height": 60, "pixels": "iVBORw0KGgo=" });
        let heading = json!({ "type": "text", "name": "heading", "characters": "Weekly\nContest 530", "x": 90, "y": 180, "width": 221.9, "height": 94, "color": { "hex": "#ffffff", "alpha": 1 }, "font": font, "lines": 2, "align": "center", "brokenAsShown": true });
        let film = json!({ "type": "image", "name": "film", "x": 20, "y": 400, "width": 60, "height": 60, "unread": "EncodingError: The source image cannot be decoded." });
        let root = json!({ "type": "frame", "name": "screen", "x": 0, "y": 0, "width": 402, "height": 874, "children": [title, heading, mascot, film] });
        let layers = json!({ "screen": { "width": 402, "height": 874, "dpr": 1 }, "backdrop": { "hex": "#000000", "alpha": 1 }, "root": root });
        write("targets/browser-orca/base.layers.json", layers.clone());
        write("targets/browser-orca/error.layers.json", layers);
        let shot = encode(&Image { width: 402, height: 874, rgba: vec![9; 402 * 874 * 4] }).unwrap();
        for name in ["ios-orca/base", "browser-orca/base", "browser-orca/error"] {
            std::fs::write(dir.join(format!("targets/{name}.png")), &shot).unwrap();
        }
    }

    /// Runs what the verb wrote as its `next` says, and lays the pages out once more.
    fn on_the_canvas(dir: &Path, wrote: &Value) -> Value {
        let read = |file: &Value| std::fs::read_to_string(file.as_str().unwrap()).unwrap();
        let step = |file: &Value| format!("await (async () => {{ {} }})()", read(file));
        let (pages, frames) = (&wrote["pages"], &wrote["packages"][0]);
        let program = [
            harness_browser::driver::page_script(crate::testing::CANVAS).unwrap(),
            format!("const canvas = canvasDouble(); globalThis.figma = canvas.figma;\n{UPLOADED}"),
            format!("{};\nupload({});\nconst laid = {};", step(&wrote["open"]), json!(read(&pages["package"])), step(&pages["run"])),
            format!("upload({});\nconst filled = {};\nconst again = {};", json!(read(&frames["package"])), step(&frames["run"]), step(&pages["run"])),
            format!("upload({});\nconst ways = {};\n{};", json!(read(&wrote["journeys"]["package"])), step(&wrote["journeys"]["run"]), step(&wrote["close"])),
            "const ids = Object.fromEntries(canvas.figma.root.children.flatMap((page) => page.children.map((one) => [one.id, page.name])));".into(),
            "process.stdout.write(JSON.stringify({ laid, filled, again, ways, ids, pages: canvas.pages() }));".into(),
        ];
        let script = dir.join("run.mjs");
        std::fs::write(&script, program.join("\n")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let out = wf_kit::proc::capture(&node, &[script.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        assert_eq!((out.code, out.timed_out), (0, false), "{}", out.stderr);
        serde_json::from_str(&out.stdout).unwrap()
    }

    #[test]
    fn given_one_screen_captured_on_both_platforms_when_it_is_drawn_then_the_iphones_cell_is_its_screenshot_with_named_elements_and_the_browsers_is_layers() {
        // Given a list of a screen's base view and its error, and a visit of it a platform
        crate::register_help();
        let dir = tempfile::tempdir().unwrap();
        visited(dir.path());

        // When it is drawn, and what it wrote is run on the canvas
        let args: Vec<String> = [("--screens", "list.json"), ("--visits", "targets"), ("--verdicts", "verdicts.json"), ("--out", "out")].iter().flat_map(|(flag, name)| [flag.to_string(), dir.path().join(name).display().to_string()]).collect();
        let wrote = app(&parse_spec(&args, &SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap();
        let ran = on_the_canvas(dir.path(), &wrote);

        // Then the area has a page a platform, each with the route's section, which leads to the other platform's
        let page = |name: &str| ran["pages"].as_array().unwrap().iter().find(|page| page["name"] == name).unwrap_or_else(|| panic!("no page {name}"))["children"][0].clone();
        let [ios, web] = ["Dashboards · iOS", "Dashboards · Web"].map(page);
        let child = |of: &Value, name: &str| of["children"].as_array().unwrap().iter().find(|one| one["name"] == name).unwrap_or_else(|| panic!("no {name}")).clone();
        assert_eq!((ios["type"].as_str(), ios["name"].as_str(), &wrote["drawn"]), (Some("SECTION"), Some("/dashboards/ci"), &json!(3)));
        let leads = |from: &Value| ran["ids"][child(from, "twin")["hyperlink"]["value"].as_str().unwrap()].clone();
        assert_eq!((leads(&ios), leads(&web)), (json!("Dashboards · Web"), json!("Dashboards · iOS")));
        // And the iPhone's cell is the screenshot with a layer without ink for the button
        let cell = child(&ios, "/dashboards/ci · base · Orca · iOS");
        assert_eq!((&cell["fills"][0]["imageHash"], cell["children"].as_array().map(Vec::len)), (&json!("hash of p1"), Some(1)), "{cell}");
        assert_eq!((&cell["children"][0]["name"], &cell["children"][0]["fills"], &cell["children"][0]["height"]), (&json!("Back · Go back"), &json!([]), &json!(40)));
        // And under it stands what the models said of the pair, which the cell carries whole
        let verdict = child(&ios, "verdict:/dashboards/ci · base · Orca · iOS")["characters"].clone();
        assert_eq!(verdict, "3 judges against the twin: 1 likely defect agreed, 0 platform style; 1 named by one only");
        assert!(cell["pluginData"]["wf_design/verdict"].as_str().unwrap().contains("It is missing."), "{cell}");
        // And the state the iPhone missed says why
        let missed = child(&ios, "/dashboards/ci · error · RunView · Orca · iOS");
        assert_eq!((&missed["children"][0]["characters"], &wrote["empty"][0]["why"]), (&json!("Not captured\nRetry is not on the screen"), &json!("Retry is not on the screen")));
        // And the browser's cell holds the text as text, the heading centred in the lines the page broke it into, and the mascot as its picture
        let screen = child(&child(&web, "/dashboards/ci · base · Orca · Web"), "screen");
        assert_eq!((child(&screen, "Reports")["characters"].as_str(), child(&screen, "mascot")["fills"][0]["type"].as_str()), (Some("Reports"), Some("IMAGE")), "{screen}");
        let heading = child(&screen, "heading");
        assert_eq!((heading["textAlignHorizontal"].as_str(), heading["textAutoResize"].as_str()), (Some("CENTER"), Some("WIDTH_AND_HEIGHT")), "{heading}");
        // And the picture the page could not read is named with why
        let skipped = wrote["skipped"].to_string();
        assert!(skipped.contains("Orca · Web") && skipped.contains("film") && skipped.contains("cannot be decoded"), "{skipped}");
        // And before the cells were drawn they were named as undrawn; laying the pages out again kept them
        let undrawn = |laid: &Value| laid.as_array().unwrap().iter().flat_map(|area| area["pages"].as_array().unwrap()).map(|page| page["undrawn"].as_array().unwrap().len()).sum::<usize>();
        assert_eq!((undrawn(&ran["laid"]), undrawn(&ran["again"])), (3, 0));
    }

    #[test]
    fn given_a_screen_whose_button_leads_to_its_error_when_it_is_drawn_then_the_journey_shows_both_cells_joined_by_an_arrow_and_a_link() {
        // Given the visited screen, whose back button leads to the error, which leads back by a control the source does not name
        crate::register_help();
        let dir = tempfile::tempdir().unwrap();
        visited(dir.path());

        // When it is drawn, and what it wrote is run on the canvas
        let args: Vec<String> = [("--screens", "list.json"), ("--visits", "targets"), ("--out", "out"), ("--skins", "orca")].iter().flat_map(|(flag, name)| [flag.to_string(), if *flag == "--skins" { name.to_string() } else { dir.path().join(name).display().to_string() }]).collect();
        let wrote = app(&parse_spec(&args, &SPEC).unwrap(), &crate::di::Wired).map_err(|f| f.error).unwrap();
        let ran = on_the_canvas(dir.path(), &wrote);

        // Then the journey holds a copy of each cell, the one left uncaptured with its reason
        let page = ran["pages"].as_array().unwrap().iter().find(|page| page["name"] == "Dashboards · Journeys · iOS").unwrap();
        let child = |name: &str| page["children"].as_array().unwrap().iter().find(|one| one["name"] == name).unwrap_or_else(|| panic!("no {name} in {page}"));
        let (base, error) = (child("/dashboards/ci · base · Orca · iOS"), child("/dashboards/ci · error · RunView · Orca · iOS"));
        assert_eq!((&base["fills"][0]["imageHash"], &error["children"][0]["characters"]), (&json!("hash of p1"), &json!("Not captured\nRetry is not on the screen")));
        // And an arrow named and labelled by the action runs between them
        let arrow = child("arrow · Go back");
        let ends = ["x", "width"].map(|key| arrow[key].as_f64().unwrap());
        assert!(ends[0] < base["x"].as_f64().unwrap() + 402.0 && ends[0] + ends[1] > error["x"].as_f64().unwrap(), "{arrow}");
        assert_eq!(child("action · Go back")["characters"], "Go back");
        // And the button carries the link, while the way back is a note and named as carried by no layer
        assert_eq!(base["children"][0]["reactions"][0]["actions"][0]["destinationId"], error["id"]);
        assert_eq!(child("notes")["characters"], "← /dashboards/ci · base · Retry");
        let ios = &ran["ways"].as_array().unwrap()[0];
        assert_eq!((&ios["links"], ios["unlinked"].as_array().map(Vec::len)), (&json!(1), Some(1)), "{ios}");
    }

    #[test]
    fn given_no_visits_when_the_app_is_asked_for_then_it_fails_with_what_is_wanted() {
        // Given a list and a place to write to, and no visits
        let args = ["--screens", "list.json", "--out", "out"].map(str::to_string);
        // When the app is asked for
        let failure = app(&parse_spec(&args, &SPEC).unwrap(), &crate::di::Wired).err().unwrap();
        // Then it says what it wants
        assert_eq!((failure.error.as_str(), failure.next), ("want --screens <list>, --visits <dir> and --out <dir>", USAGE));
    }
}
