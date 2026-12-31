//! `wf design tokens`: the code's numeric tokens as variables of the canvas. It writes the program that fills the
//! collections and binds one page's values to them.
use super::Wiring;
use crate::application::draw::DrawTokens;
use crate::application::ports::{Place, Sources};
use crate::application::{failed, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

pub(super) const SPEC: Spec = Spec { values: &["tokens", "page", "out"], positional: Positional::None, ..Spec::NONE };

pub(super) fn tokens(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let usage = "wf design tokens --out <file> [--page <name>] [--tokens <file>]";
    let Some(out) = p.val("out") else {
        return Err(failed("want --out <file>", usage));
    };
    let at = Sources { tokens: p.val("tokens").map(str::to_string), ..Sources::default() };
    wired.design(Place::default(), at).run(DrawTokens { page: p.val("page").unwrap_or(super::library::PAGE), out: Path::new(out) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tokens(p: &Parsed) -> Result<Value, Failure> {
        super::tokens(p, &crate::di::Wired)
    }
    use wf_kit::args::parse_spec;


    #[test]
    fn given_hand_made_variables_and_a_drawn_page_when_the_token_script_runs_then_the_collections_hold_the_codes_tokens_and_equal_values_follow_them() {
        // Given a token source of two spaces, one font size and two radii of one value
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-tokens-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("tokens.ts");
        std::fs::write(&source, "export const tokens = {\n  space: {\n    2: 8,\n    4: 16,\n  } as const,\n  size: {\n    sm: 13,\n  } as const,\n  radius: {\n    lg: 12,\n    nav: 12,\n  } as const,\n} as const;\n").unwrap();
        // And a file where two skins' themes name a background, one of them a colour the other lacks, and one skin
        // holds a colour no swatch names
        let themed = r#"
            const scheme = figma.variables.createVariableCollection('Scheme');
            const skins = figma.variables.createVariableCollection('Skin'); skins.renameMode(skins.modes[0].modeId, 'orca'); skins.addMode('rn');
            for (const name of ['orca/compact/background', 'rn/compact/background', 'orca/colors/only', 'orca/unnamed/0a0a0a_ffffff']) figma.variables.createVariable(name, scheme, 'COLOR');
        "#;
        // And whose hand-made Radius collection holds lg at 10 and a `full` the code does not have, and a page
        // with a card (12 at three corners, 7 at one; a gap of 8, 16 to the left, 3 above), a label of 13, a note
        // of 11 and an instance with corners of 12
        let draw = r#"
            const hand = figma.variables.createVariableCollection('Radius');
            figma.variables.createVariable('radius/lg', hand, 'FLOAT').setValueForMode(hand.modes[0].modeId, 10);
            figma.variables.createVariable('radius/full', hand, 'FLOAT').setValueForMode(hand.modes[0].modeId, 999);
            const page = figma.createPage(); page.name = 'Library (generated)';
            const card = figma.createComponent(); card.name = 'Card'; page.appendChild(card);
            Object.assign(card, { topLeftRadius: 12, topRightRadius: 12, bottomRightRadius: 12, bottomLeftRadius: 7, layoutMode: 'VERTICAL', itemSpacing: 8, paddingLeft: 16, paddingRight: 0, paddingTop: 3, paddingBottom: 0 });
            const label = figma.createText(); label.name = 'Label'; label.fontName = { family: 'Inter', style: 'Regular' }; label.fontSize = 13; card.appendChild(label);
            const note = figma.createText(); note.name = 'Note'; note.fontName = { family: 'Inter', style: 'Regular' }; note.fontSize = 11; card.appendChild(note);
            const placed = card.createInstance(); placed.name = 'Placed'; placed.topLeftRadius = 12; page.appendChild(placed);
        "#;

        // When the script is written from that source and run twice on that file
        let script = dir.join("tokens.js");
        let args: Vec<String> = ["--tokens", source.to_str().unwrap(), "--out", script.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let wrote = tokens(&parse_spec(&args, &SPEC).unwrap()).map_err(|f| f.error).unwrap();
        let run = std::fs::read_to_string(&script).unwrap();
        let double = harness_browser::driver::page_script(crate::testing::CANVAS).unwrap();
        let program = dir.join("run.mjs");
        std::fs::write(&program, format!("{double}\nconst canvas = canvasDouble(); globalThis.figma = canvas.figma;\n{themed}\n{draw}\nconst run = async () => {{ {run} }};\nconst first = await run(); const second = await run();\nconsole.log(JSON.stringify([first, second, canvas.pages(), canvas.variables()]));")).unwrap();
        let node = std::env::var("WF_NODE").unwrap_or_else(|_| "node".into());
        let ran = wf_kit::proc::capture(&node, &[program.display().to_string()], None, Some(std::time::Duration::from_secs(60)));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((ran.code, ran.timed_out), (0, false), "{}", ran.stderr);
        let ran: Value = serde_json::from_str(&ran.stdout).unwrap();

        // Then the verb says what the script will hold
        assert_eq!((&wrote["page"], &wrote["tokens"], &wrote["collections"]), (&json!("Library (generated)"), &json!(5), &json!([{ "collection": "Space", "variables": 2 }, { "collection": "Radius", "variables": 2 }, { "collection": "Font size", "variables": 1 }])));
        // And the file holds the three collections with the code's tokens alone, each scoped to what it sizes
        let collection = |name: &str| ran[3].as_array().unwrap().iter().find(|one| one["name"] == name).cloned().unwrap_or_default();
        let held = |name: &str| collection(name)["variables"].as_array().unwrap().iter().map(|one| json!([one["name"], one["values"]["Value"], one["scopes"]])).collect::<Vec<_>>();
        assert_eq!(held("Space"), [json!(["space/2", 8, ["GAP", "WIDTH_HEIGHT"]]), json!(["space/4", 16, ["GAP", "WIDTH_HEIGHT"]])]);
        assert_eq!(held("Radius"), [json!(["radius/lg", 12, ["CORNER_RADIUS"]]), json!(["radius/nav", 12, ["CORNER_RADIUS"]])], "full is gone, lg holds the code's value");
        assert_eq!(held("Font size"), [json!(["font-size/sm", 13, ["FONT_SIZE"]])]);
        // And the first run says what it made, changed and removed
        assert_eq!(ran[0]["collections"][1], json!({ "collection": "Radius", "variables": 2, "created": ["radius/nav"], "changed": ["radius/lg"], "removed": ["radius/full"] }));
        assert_eq!(ran[0]["collections"][0]["created"], json!(["space/2", "space/4"]));

        // And each value that equals a token follows its variable, the first declared of two that hold it
        let id = |of: &str, name: &str| collection(of)["variables"].as_array().unwrap().iter().find(|one| one["name"] == name).map(|one| json!({ "type": "VARIABLE_ALIAS", "id": one["id"] })).unwrap_or_default();
        let card = &ran[2][0]["children"][0];
        let lg = id("Radius", "radius/lg");
        assert_eq!(card["boundVariables"], json!({ "topLeftRadius": lg, "topRightRadius": lg, "bottomRightRadius": lg, "itemSpacing": id("Space", "space/2"), "paddingLeft": id("Space", "space/4") }), "{card}");
        assert_eq!(card["children"][0]["boundVariables"], json!({ "fontSize": id("Font size", "font-size/sm") }));
        // While a value no token holds stays as it is and is counted, and an instance is left alone
        assert_eq!((&card["children"][1]["boundVariables"], &ran[2][0]["children"][1]["boundVariables"]), (&Value::Null, &Value::Null));
        assert_eq!((&ran[0]["bound"], &ran[0]["newly"], &ran[0]["offToken"]), (&json!(6), &json!(6), &json!({ "radius": { "7": 1 }, "space": { "3": 1 }, "size": { "11": 1 } })));
        // And the Skin collection holds the background both themes name, following each skin's own in its mode; the
        // colour one skin lacks is named as partial, and the unnamed one is left out
        let own = |name: &str| id("Scheme", name);
        let shared: Vec<Value> = collection("Skin")["variables"].as_array().unwrap().iter().map(|one| json!([one["name"], one["values"]])).collect();
        assert_eq!(shared, [json!(["compact/background", { "orca": own("orca/compact/background"), "rn": own("rn/compact/background") }])]);
        assert_eq!((&ran[0]["skin"], &ran[1]["skin"]), (&json!({ "variables": 1, "created": ["compact/background"], "partial": ["colors/only"] }), &json!({ "variables": 1, "created": [], "partial": ["colors/only"] })));
        // And the second run finds all of it done
        assert_eq!((&ran[1]["bound"], &ran[1]["newly"], &ran[1]["collections"][1]), (&json!(6), &json!(0), &json!({ "collection": "Radius", "variables": 2, "created": [], "changed": [], "removed": [] })));
    }
}
