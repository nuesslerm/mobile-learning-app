//! `wf figma tokens`: the code's numeric tokens as Figma variables. It writes the script that fills the collections
//! and binds one page's values to them; nothing here talks to Figma.
use super::figma::{failed, runnable, Failure};
use crate::domain::figma_tokens::Tokens;
use serde_json::{json, Value};
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

const SCRIPT: &str = include_str!("figma_tokens.mts");
/// The one file the app's spacing, radii and font sizes are declared in.
const SOURCE: &str = "frontend/libraries/tamagui-design-system/src/core/theme/tokens.ts";
pub(super) const SPEC: Spec = Spec { values: &["tokens", "page", "out"], positional: Positional::None, ..Spec::NONE };

/// The tokens of `--tokens <file>`, or of the app's token source.
pub(super) fn source(p: &Parsed) -> Result<Tokens, Failure> {
    let file = p.val("tokens").map(std::path::PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(SOURCE));
    let next = "give --tokens the file that declares space, size and radius as `<key>: <number>` literals";
    let text = std::fs::read_to_string(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), next))?;
    Tokens::read(&text).map_err(|e| failed(format!("{}: {e}", file.display()), next))
}

pub(super) fn tokens(p: &Parsed) -> Result<Value, Failure> {
    let usage = "wf figma tokens --out <file> [--page <name>] [--tokens <file>]";
    let Some(out) = p.val("out") else {
        return Err(failed("want --out <file>", usage));
    };
    let page = p.val("page").unwrap_or("Library (generated)");
    let tokens = source(p)?;
    let groups = tokens.data();
    let text = format!("{}\nreturn await syncTokens({});\n", runnable(SCRIPT)?, json!({ "page": page, "groups": groups }));
    let write = Path::new(out).parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(out, &text));
    write.map_err(|e| failed(format!("cannot write {out}: {e}"), "give --out a file that can be written"))?;
    let collections: Vec<Value> = groups.as_array().into_iter().flatten().map(|group| json!({ "collection": group["collection"], "variables": group["tokens"].as_array().map_or(0, Vec::len) })).collect();
    Ok(json!({ "script": out, "chars": text.chars().count(), "page": page, "tokens": tokens.count(), "collections": collections }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wf_kit::args::parse_spec;

    const CANVAS: &str = include_str!("figma_canvas_double.mts");

    #[test]
    fn given_hand_made_variables_and_a_drawn_page_when_the_token_script_runs_then_the_collections_hold_the_codes_tokens_and_equal_values_follow_them() {
        // Given a token source of two spaces, one font size and two radii of one value
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-figma-tokens-{}", std::process::id()));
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
        let double = super::super::driver::page_script(CANVAS).unwrap();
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
