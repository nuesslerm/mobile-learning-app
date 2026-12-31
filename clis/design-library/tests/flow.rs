//! The flow tests of `wf design`: the thin binary's argv, with files on disk standing in for the showcase and no browser.
use serde_json::{json, Value};
use wf_testkit::{run_wf, RunOpts, RunResult};

fn line(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("json {:?}: {e}\n{}", r.stdout, r.stderr))
}

#[test]
fn given_a_skin_contract_and_a_showcase_that_names_two_of_its_three_members_when_coverage_is_asked_then_the_third_is_missing() {
    // Given a contract of three members, and showcase items that reach two of them through the skin
    let dir = tempfile::tempdir().unwrap();
    let contract = dir.path().join("Skin.ts");
    std::fs::write(&contract, "export interface Skin {\n  Button: unknown;\n  Card?: unknown;\n  Chip: unknown;\n}\n").unwrap();
    let showcase = dir.path().join("items");
    std::fs::create_dir(&showcase).unwrap();
    std::fs::write(showcase.join("basics.tsx"), "export const item = () => <skin.Button><skin.Card /></skin.Button>;\n").unwrap();

    // When coverage is asked under the new noun
    let ran = run_wf(&["design", "coverage", "--contract", contract.to_str().unwrap(), "--showcase", showcase.to_str().unwrap()], &RunOpts::default());

    // Then the one line names the command, the counts and the member no item shows
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let answer = line(&ran);
    assert_eq!((&answer["ok"], &answer["command"], &answer["result"]), (&json!(true), &json!("design coverage"), &json!({ "members": 3, "shown": 2, "missing": ["Chip"] })), "{answer}");
}

#[test]
fn given_a_token_source_when_the_token_script_is_asked_then_it_is_written_and_each_collection_is_counted() {
    // Given a token source of two spaces, one size and one radius
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("tokens.ts");
    std::fs::write(&source, "export const tokens = {\n  space: {\n    1: 4,\n    2: 8,\n  },\n  size: {\n    4: 16,\n  },\n  radius: {\n    md: 8,\n  },\n};\n").unwrap();
    let out = dir.path().join("out/tokens.js");

    // When the script is asked
    let ran = run_wf(&["design", "tokens", "--tokens", source.to_str().unwrap(), "--out", out.to_str().unwrap()], &RunOpts::default());

    // Then the script is on disk and the line counts what it will sync
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let answer = line(&ran);
    assert_eq!((&answer["command"], &answer["result"]["tokens"]), (&json!("design tokens"), &json!(4)), "{answer}");
    let written = std::fs::read_to_string(&out).unwrap();
    assert!(written.contains("syncTokens(") && answer["result"]["chars"] == json!(written.chars().count()), "{answer}");
}

#[test]
fn given_captured_states_of_two_components_when_the_structure_script_is_asked_then_it_is_written_and_the_plan_is_counted() {
    // Given one skin's captures: a card in two states and an icon in one
    let dir = tempfile::tempdir().unwrap();
    let layers = dir.path().join("layers");
    std::fs::create_dir_all(&layers).unwrap();
    for state in ["card.default", "card.pressed", "icon.default"] {
        std::fs::write(layers.join(format!("{state}.json")), r#"{"root":{"type":"frame","width":24,"height":24}}"#).unwrap();
    }
    let out = dir.path().join("out/structure.js");
    let asked = |more: &[&str]| run_wf(&[&["design", "structure", "--layers", layers.to_str().unwrap(), "--out", out.to_str().unwrap()], more].concat(), &RunOpts::default());

    // When the script is asked for two skins, then as a check only
    let drawn = asked(&["--skins", "orca,rn"]);
    let draws = std::fs::read_to_string(&out).unwrap();
    let checked = asked(&["--skins", "orca,rn", "--check"]);
    let checks = std::fs::read_to_string(&out).unwrap();

    // Then the line names the pages in their order and counts the components and the cells of every page's grid
    assert_eq!(drawn.exit_code, 0, "{}{}", drawn.stdout, drawn.stderr);
    let answer = line(&drawn);
    assert_eq!(
        (&answer["command"], &answer["result"]["pages"], &answer["result"]["components"], &answer["result"]["cells"], &answer["result"]["check"]),
        (&json!("design structure"), &json!(["Components", "Orca", "RN", "Compare · Dark", "Compare · Light"]), &json!(2), &json!(30), &json!(false)),
        "{answer}"
    );
    assert!(draws.contains("structureLibrary(") && answer["result"]["chars"] == json!(draws.chars().count()), "{answer}");

    // And the check is the same plan that lays nothing out
    assert_eq!((checked.exit_code, &line(&checked)["result"]["check"]), (0, &json!(true)), "{}{}", checked.stdout, checked.stderr);
    assert!(checks != draws && checks.contains("\"check\":true"), "the check script does not differ from the drawing one");
}

#[test]
fn given_no_output_file_when_the_structure_script_is_asked_then_it_fails_with_what_is_wanted() {
    // Given captures and no --out
    let dir = tempfile::tempdir().unwrap();

    // When the script is asked
    let ran = run_wf(&["design", "structure", "--layers", dir.path().to_str().unwrap()], &RunOpts::default());

    // Then it fails and says what it wants
    assert_ne!(ran.exit_code, 0, "{}", ran.stdout);
    assert!(format!("{}{}", ran.stdout, ran.stderr).contains("want --layers <dir> and --out <file>"), "{}{}", ran.stdout, ran.stderr);
}

#[test]
fn given_two_written_scripts_when_they_are_packed_then_the_upload_and_a_short_script_each_are_on_disk_in_their_order() {
    // Given two scripts on disk
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (dir.path().join("draw.js"), dir.path().join("check.js"));
    std::fs::write(&first, "return { drawn: 'Compare · Dark' };\n").unwrap();
    std::fs::write(&second, "return { findings: [] };\n").unwrap();
    let out = dir.path().join("packed");

    // When they are packed
    let ran = run_wf(&["design", "pack", first.to_str().unwrap(), second.to_str().unwrap(), "--out", out.to_str().unwrap()], &RunOpts::default());

    // Then the line names the upload with its type, and a short script a script in the order given
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let answer = line(&ran);
    let result = &answer["result"];
    assert_eq!((&answer["command"], &result["type"], &result["runs"][0]["of"], &result["runs"][1]["of"]), (&json!("design pack"), &json!("image/svg+xml"), &json!(first), &json!(second)), "{answer}");
    let on_disk = |file: &Value| std::fs::read_to_string(file.as_str().unwrap()).unwrap();
    let package = on_disk(&result["package"]);
    assert!(result["bytes"] == json!(package.len()) && package.contains("<text id=\"01-draw\"") && package.contains("<text id=\"02-check\""), "{answer}");
    // And each short script names its script in the package, open and close stand beside them
    assert!(on_disk(&result["runs"][0]["script"]).contains("\"name\":\"01-draw\"") && on_disk(&result["runs"][1]["script"]).contains("\"name\":\"02-check\""), "{answer}");
    assert!(on_disk(&result["open"]).contains("\"step\":\"open\"") && on_disk(&result["close"]).contains("\"step\":\"close\""), "{answer}");
}

#[test]
fn given_a_script_that_is_not_on_disk_when_it_is_packed_then_it_fails_naming_the_file() {
    // Given a path no script is at
    let dir = tempfile::tempdir().unwrap();
    let absent = dir.path().join("absent.js");

    // When it is packed
    let ran = run_wf(&["design", "pack", absent.to_str().unwrap(), "--out", dir.path().join("packed").to_str().unwrap()], &RunOpts::default());

    // Then it fails, names the file, and writes no package
    assert_ne!(ran.exit_code, 0, "{}", ran.stdout);
    let answer = line(&ran);
    assert!(answer["ok"] == json!(false) && answer["error"].as_str().unwrap().contains("absent.js"), "{answer}");
    assert!(!dir.path().join("packed").exists());
}

#[test]
fn given_the_noun_was_renamed_when_the_old_noun_is_asked_then_it_is_not_a_command() {
    // Given the binary that serves `design`
    // When the old noun is asked
    let ran = run_wf(&["figma", "coverage"], &RunOpts::default());

    // Then nothing answers under it: no alias
    assert_ne!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    assert!(!ran.stdout.contains("\"ok\":true"), "{}", ran.stdout);
}
