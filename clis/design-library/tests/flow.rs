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
fn given_the_noun_was_renamed_when_the_old_noun_is_asked_then_it_is_not_a_command() {
    // Given the binary that serves `design`
    // When the old noun is asked
    let ran = run_wf(&["figma", "coverage"], &RunOpts::default());

    // Then nothing answers under it: no alias
    assert_ne!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    assert!(!ran.stdout.contains("\"ok\":true"), "{}", ran.stdout);
}
