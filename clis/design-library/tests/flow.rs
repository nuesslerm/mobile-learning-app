//! The flow tests of `wf design`: the thin binary's argv, with files on disk standing in for the showcase and no browser.
//! Publishing runs against a double of the container's browser, which holds a Figma editor in a file.
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;
use wf_testkit::{create_sh_stub, node_path, run_wf, spawn_wf, RunOpts, RunResult};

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
    std::fs::write(dir.join("state.json"), json!({ "unpublished": unpublished, "signedOut": signed_out, "history": ["an older publish"], "calls": [] }).to_string()).unwrap();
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
fn given_a_library_file_with_more_unpublished_changes_than_the_dialog_holds_at_once_when_it_is_published_then_the_history_entry_names_the_commit_and_each_and_a_second_publish_presses_nothing() {
    // Given a signed-in browser whose editor lists three components and a collection as unpublished, two rows at a time,
    // redraws the button that opens the list as it is pressed, and shows the 118 changes of an earlier look first
    let dir = tempfile::tempdir().unwrap();
    let opts = browser(dir.path(), json!([["Components", "CompactHeader", "Modified"], ["Components", "Card", "Added"], ["Components", "Chip", "Removed"], ["Variable collections", "Space", "Added"]]), false);
    let head = std::process::Command::new("git").args(["rev-parse", "--short=9", "HEAD"]).output().unwrap();
    let commit = String::from_utf8(head.stdout).unwrap().trim().to_string();

    // When what is unpublished is asked for
    let listed = line(&run_wf(&["design", "unpublished", "--file", "FILEKEY", "--profile", "figma-test"], &opts));

    // Then every change is listed in its group, the dialog was cancelled and nothing was published
    let change = |group: &str, name: &str, change: &str| json!({ "group": group, "name": name, "change": change });
    let every = json!([change("Components", "CompactHeader", "Modified"), change("Components", "Card", "Added"), change("Components", "Chip", "Removed"), change("Variable collections", "Space", "Added")]);
    assert_eq!((&listed["ok"], &listed["result"]["unpublished"], &listed["result"]["changes"]), (&json!(true), &json!(4), &every), "{listed}");
    let looked = editor(dir.path());
    assert_eq!((&looked["phase"], &looked["history"]), (&json!("libraries"), &json!(["an older publish"])));
    // And the browser ran under the asked profile, and was quit at the end
    assert_eq!((&looked["profile"], &looked["browser"], calls(&looked).last()), (&json!("figma-test"), &json!("quit"), Some(&"quit")), "{looked}");

    // When the library is published and recorded, on a machine whose ffmpeg keeps what it is given
    let (video, ffmpeg) = (dir.path().join("publish.mp4"), dir.path().join("ffmpeg"));
    create_sh_stub(&ffmpeg, "for last; do :; done; cat > \"$last\"");
    let ran = run_wf(&["design", "publish", "--file", "FILEKEY", "--profile", "figma-test", "--record", video.to_str().unwrap()], &opts.clone().env("FFMPEG_PATH", ffmpeg.to_str().unwrap()));

    // Then the description names the commit and each change, and is the newest entry of the file's history
    let published = line(&ran);
    let said = format!("{commit} · CompactHeader (modified), Card (added), Chip (removed), Space (added)");
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!((&published["command"], &published["result"]["published"], &published["result"]["commit"]), (&json!("design publish"), &json!(4), &json!(commit)), "{published}");
    assert_eq!((&published["result"]["description"], &published["result"]["history"]), (&json!(said), &json!(said)), "{published}");
    let after = editor(dir.path());
    assert_eq!((&after["url"], &after["history"], &after["browser"]), (&json!("https://www.figma.com/design/FILEKEY"), &json!([said, "an older publish"]), &json!("quit")), "{after}");

    // And the recording holds the browser's pictures
    assert_eq!(published["result"]["recording"], json!(video), "{published}");
    assert!(std::fs::read_to_string(&video).unwrap().starts_with("the files"));

    // When it is published again
    let again = line(&run_wf(&["design", "publish", "--file", "FILEKEY", "--profile", "figma-test"], &opts));

    // Then nothing is published and the history gains no entry
    assert_eq!((&again["result"]["published"], &again["result"]["history"], editor(dir.path())["history"].as_array().map(Vec::len)), (&json!(0), &json!(null), Some(2)), "{again}");
}

#[test]
fn given_a_browser_whose_figma_sign_in_expired_or_no_container_runtime_when_the_library_is_published_then_the_line_says_what_to_do_once() {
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
}

#[test]
fn given_two_nodes_when_they_are_filmed_then_the_browser_shows_each_in_turn_and_the_video_holds_its_pictures() {
    // Given a signed-in browser and an ffmpeg that keeps what it is given
    let dir = tempfile::tempdir().unwrap();
    let (video, ffmpeg) = (dir.path().join("film.mp4"), dir.path().join("ffmpeg"));
    create_sh_stub(&ffmpeg, "for last; do :; done; cat > \"$last\"");
    // Each node is held on screen for 6 s, so two of them run past the 15 s a run is given by default.
    let opts = RunOpts { timeout: Some(Duration::from_secs(60)), ..browser(dir.path(), json!([]), false).env("FFMPEG_PATH", ffmpeg.to_str().unwrap()) };

    // When two nodes of a file are filmed
    let filmed = line(&run_wf(&["design", "film", "--file", "FILEKEY", "--nodes", "23:1030,34:944", "--record", video.to_str().unwrap()], &opts));

    // Then the browser ends on the second node, was quit, and the video holds its pictures
    assert_eq!((&filmed["ok"], &filmed["result"]["recording"]), (&json!(true), &json!(video)), "{filmed}");
    let after = editor(dir.path());
    assert_eq!((&after["url"], &after["browser"]), (&json!("https://www.figma.com/design/FILEKEY?node-id=34-944"), &json!("quit")), "{after}");
    assert!(std::fs::read_to_string(&video).unwrap().starts_with("the files"));
}

/// The status and body of `path` on the viewer that `backend` serves; a `tap` posts one instead.
fn viewer(backend: &str, path: &str, tap: bool) -> (u16, Vec<u8>) {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(None).build().into();
    let at = format!("{backend}{path}");
    let mut answer = if tap { agent.post(&at).send(r#"{"type":"tap","x":250,"y":400}"#) } else { agent.get(&at).call() }.unwrap_or_else(|e| panic!("{path}: {e}"));
    (answer.status().as_u16(), answer.body_mut().read_to_vec().unwrap())
}

#[test]
fn given_a_signed_out_browser_when_its_owner_opens_the_link_and_signs_in_then_only_that_link_showed_the_page_and_it_says_so_after() {
    // Given a signed-out browser, on a machine that is on a tailnet
    let dir = tempfile::tempdir().unwrap();
    let (bin, routes) = (dir.path().join("bin"), dir.path().join("routes.log"));
    std::fs::create_dir(&bin).unwrap();
    create_sh_stub(&bin.join("tailscale"), &format!("case \"$1 $2\" in 'serve status') ;; 'status --json') echo '{{\"Self\":{{\"DNSName\":\"mac.tail1234.ts.net.\"}}}}';; *) echo \"$@\" >> '{}';; esac", routes.display()));
    let opts = browser(dir.path(), json!([]), true).bin_dir(&bin);

    // When a sign-in is asked for
    let mut run = spawn_wf(&["design", "publish", "--sign-in", "--profile", "figma-test"], &opts);
    let said = regex::Regex::new(r"sign in to Figma at https://mac\.tail1234\.ts\.net:(\d+)/\?t=([A-Za-z0-9_-]{40,})").unwrap();
    let (port, token) = waits::wait_until("the link", Duration::from_secs(30), || said.captures(&run.out()).map(|found| (found[1].to_string(), found[2].to_string()))).unwrap_or_else(|e| panic!("{e}: {}", run.out()));

    // Then the tailnet leads to a viewer on this machine alone, which shows the page to the link and to nothing else
    let backend = format!("http://127.0.0.1:{port}");
    assert_eq!(std::fs::read_to_string(&routes).unwrap().trim(), format!("serve --bg --https={port} {backend}"));
    assert_eq!((viewer(&backend, "/", false).0, viewer(&backend, "/frame?t=guess", false).0), (403, 403));
    assert_eq!(viewer(&backend, &format!("/frame?t={token}"), false), (200, b"the sign-in page".to_vec()));

    // When the owner signs in on it
    assert_eq!(viewer(&backend, &format!("/input?t={token}"), true).0, 204);

    // Then the line names the profile that holds the sign-in, the browser opened on the sign-in page of a phone's width was quit, and the link says it is over
    let code = run.wait(Duration::from_secs(30));
    let after = editor(dir.path());
    assert!(code == Some(0) && run.out().contains(r#""signed_in":"figma-test""#), "{code:?} {}", run.out());
    assert_eq!((&after["screen"], &after["signedOut"], &after["browser"]), (&json!("500x1000"), &json!(false), &json!("quit")), "{after}");
    assert_eq!(std::fs::read_to_string(&routes).unwrap().lines().last(), Some(format!("serve --bg --https={port} text:Signed in. You can close this page.").as_str()));
}
