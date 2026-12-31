//! The flow tests of `wf design`: the thin binary's argv, with files on disk standing in for the showcase and no browser.
//! Publishing runs against a double of the container's browser, which holds a Figma editor in a file.
use serde_json::{json, Value};
use std::path::Path;
use wf_testkit::{node_path, run_wf, RunOpts, RunResult};

const BROWSER: &str = include_str!("flow/support/browser_double.mts");

fn line(r: &RunResult) -> Value {
    serde_json::from_str(r.stdout.trim()).unwrap_or_else(|e| panic!("json {:?}: {e}\n{}", r.stdout, r.stderr))
}

#[test]
fn given_a_skin_contract_and_a_showcase_that_names_two_of_its_three_members_when_coverage_is_asked_then_the_third_is_missing_and_neither_is_drawn() {
    // Given a contract of three members, and showcase items that reach two of them through the skin
    let dir = tempfile::tempdir().unwrap();
    let contract = dir.path().join("Skin.ts");
    std::fs::write(&contract, "export interface Skin {\n  Button: unknown;\n  Card?: unknown;\n  Chip: unknown;\n}\n").unwrap();
    let showcase = dir.path().join("items");
    std::fs::create_dir(&showcase).unwrap();
    std::fs::write(showcase.join("basics.tsx"), "export const item = () => <skin.Button><skin.Card /></skin.Button>;\n").unwrap();
    // And a catalog that declares a state of the button, which no record holds
    let (catalog, record) = (dir.path().join("catalog.ts"), dir.path().join("fingerprints.json"));
    std::fs::write(&catalog, "[{ id: 'button', group: 'basics', title: 'Button', states: ['default'] }]").unwrap();

    // When coverage is asked under the new noun
    let at = |path: &std::path::Path| path.display().to_string();
    let ran = run_wf(&["design", "coverage", "--contract", &at(&contract), "--showcase", &at(&showcase), "--catalog", &at(&catalog), "--fingerprints", &at(&record)], &RunOpts::default());

    // Then the one line names the command, the counts, the member no item shows and the two not drawn
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let answer = line(&ran);
    assert_eq!((&answer["ok"], &answer["command"], &answer["result"]), (&json!(true), &json!("design coverage"), &json!({ "members": 3, "shown": 2, "drawn": 0, "missing": ["Chip"], "undrawn": ["Button", "Card"] })), "{answer}");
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

/// A browser double in `dir` whose editor holds `unpublished` as `[group, name, change]` rows: the options that point `wf` at it.
fn browser(dir: &Path, unpublished: Value, signed_out: bool) -> RunOpts {
    std::fs::write(dir.join("browser.mts"), BROWSER).unwrap();
    std::fs::write(dir.join("state.json"), json!({ "unpublished": unpublished, "signedOut": signed_out, "signsIn": false, "looks": 0, "history": ["an older publish"], "calls": [] }).to_string()).unwrap();
    let shim = dir.join("browser");
    std::fs::write(&shim, format!("#!/bin/sh\nexec '{}' '{}' \"$@\"\n", node_path().expect("node on PATH").display(), dir.join("browser.mts").display())).unwrap();
    std::fs::set_permissions(&shim, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    RunOpts::default().env("WF_DESIGN_BROWSER", shim.to_str().unwrap())
}

fn editor(dir: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join("state.json")).unwrap()).unwrap()
}

fn calls(editor: &Value) -> Vec<&str> {
    editor["calls"].as_array().unwrap().iter().filter_map(Value::as_str).collect()
}

#[test]
fn given_a_library_file_with_two_unpublished_changes_when_it_is_published_then_the_history_entry_names_the_commit_and_both_and_a_second_publish_presses_nothing() {
    // Given a signed-in browser whose editor lists a modified component and an added collection as unpublished
    let dir = tempfile::tempdir().unwrap();
    let opts = browser(dir.path(), json!([["Components", "CompactHeader", "Modified"], ["Variable collections", "Space", "Added"]]), false);
    let head = std::process::Command::new("git").args(["rev-parse", "--short=9", "HEAD"]).output().unwrap();
    let commit = String::from_utf8(head.stdout).unwrap().trim().to_string();

    // When what is unpublished is asked for
    let listed = line(&run_wf(&["design", "unpublished", "--file", "FILEKEY", "--profile", "figma-test"], &opts));

    // Then both changes are listed, the dialog was cancelled and nothing was published
    assert_eq!((&listed["ok"], &listed["result"]["unpublished"], &listed["result"]["changes"][0]), (&json!(true), &json!(2), &json!({ "group": "Components", "name": "CompactHeader", "change": "Modified" })), "{listed}");
    let looked = editor(dir.path());
    assert_eq!((&looked["phase"], &looked["history"]), (&json!("libraries"), &json!(["an older publish"])));
    // And the browser ran under the asked profile with no viewer of its screen, and was quit at the end
    assert_eq!((&looked["profile"], &looked["viewed"], &looked["browser"], calls(&looked).last()), (&json!("figma-test"), &json!(false), &json!("quit"), Some(&"quit")), "{looked}");

    // When the library is published
    let ran = run_wf(&["design", "publish", "--file", "FILEKEY", "--profile", "figma-test"], &opts);

    // Then the description names the commit and both changes, and is the newest entry of the file's history
    let published = line(&ran);
    let said = format!("{commit} · CompactHeader (modified), Space (added)");
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!((&published["command"], &published["result"]["published"], &published["result"]["commit"]), (&json!("design publish"), &json!(2), &json!(commit)), "{published}");
    assert_eq!((&published["result"]["description"], &published["result"]["history"]), (&json!(said), &json!(said)), "{published}");
    let after = editor(dir.path());
    assert_eq!((&after["url"], &after["history"], &after["browser"]), (&json!("https://www.figma.com/design/FILEKEY"), &json!([said, "an older publish"]), &json!("quit")), "{after}");

    // When it is published again
    let again = line(&run_wf(&["design", "publish", "--file", "FILEKEY", "--profile", "figma-test"], &opts));

    // Then nothing is published and the history gains no entry
    assert_eq!((&again["result"]["published"], &again["result"]["history"], editor(dir.path())["history"].as_array().map(Vec::len)), (&json!(0), &json!(null), Some(2)), "{again}");
}

#[test]
fn given_a_browser_whose_figma_sign_in_expired_or_no_container_runtime_when_the_library_is_published_then_the_line_says_what_to_do_once_and_a_sign_in_waits_for_the_owner() {
    // Given a browser that shows Figma's sign-in page
    let dir = tempfile::tempdir().unwrap();
    let signed_out = browser(dir.path(), json!([["Components", "Card", "Added"]]), true);
    // And a place where nothing can start one
    let absent = RunOpts::default().env("WF_DESIGN_BROWSER", dir.path().join("none").to_str().unwrap());

    // When the library is published under each
    let (expired, missing) = (run_wf(&["design", "publish", "--file", "FILEKEY"], &signed_out), run_wf(&["design", "publish", "--file", "FILEKEY"], &absent));

    // Then both fail: the first asks for one sign-in, pressed nothing and quit the browser, the second names the container runtime
    let (expired_line, missing_line) = (line(&expired), line(&missing));
    assert_eq!((expired.exit_code, missing.exit_code), (1, 1));
    assert_eq!(expired_line["error"], json!("Figma is signed out in the container's browser"), "{expired_line}");
    assert!(expired_line["next"].as_str().is_some_and(|next| next.starts_with("sign in once: wf design publish --sign-in")), "{expired_line}");
    assert_eq!(calls(&editor(dir.path())), ["state", "quit"]);
    assert!(missing_line["error"].as_str().is_some_and(|e| e.starts_with("cannot start the container's browser")) && missing_line["next"].as_str().is_some_and(|n| n.contains("container runtime")), "{missing_line}");

    // When the owner asks to sign in, and signs in on the page that shows
    let mut state = editor(dir.path());
    state["signsIn"] = json!(true);
    state["calls"] = json!([]);
    std::fs::write(dir.path().join("state.json"), state.to_string()).unwrap();
    let ran = run_wf(&["design", "publish", "--sign-in", "--profile", "figma-test"], &signed_out);

    // Then the browser opened on the sign-in page with a viewer of its screen, and the run says where the owner sees it
    let (signed_in, after) = (line(&ran), editor(dir.path()));
    assert_eq!((&after["viewed"], &after["screen"]), (&json!(true), &json!("760x1100")), "{after}");
    assert!(ran.stderr.contains("sign in to Figma at http://127.0.0.1:16080/vnc.html"), "{}", ran.stderr);
    // And the line comes once Figma is signed in, after looks at the tabs' addresses alone, and the browser was quit, which saves the sign-in
    assert_eq!((&signed_in["result"]["signed_in"], &after["url"], &after["signedOut"]), (&json!("figma-test"), &json!("https://www.figma.com/files/recent"), &json!(false)), "{signed_in} {after}");
    assert_eq!((calls(&after), &after["browser"]), (vec!["where", "where", "quit"], &json!("quit")), "{after}");
}
