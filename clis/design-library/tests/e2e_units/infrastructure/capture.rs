use crate::showcase::{browser_session, line, serve_page};
use serde_json::{json, Value};

// A showcase of one specimen per page: 10 wide at first, at its real width a moment later, absent for the state `absent`,
// light where the link says scheme=light, as the browser's colour scheme for the state `system`, and 3000 high on a page
// that does not scroll for the state `tall`.
const SHOWCASE_PAGE: &str = r#"<!doctype html><title>showcase</title><body style="margin:0;background:rgb(10,10,11)"><script>
const asked = new URLSearchParams(location.search);
if (asked.get('state') !== 'absent') {
  const box = document.createElement('div');
  box.dataset.testid = 'ShowcaseSpecimen';
  const tall = asked.get('state') === 'tall';
  const light = asked.get('state') === 'system' ? matchMedia('(prefers-color-scheme: light)').matches : asked.get('scheme') === 'light';
  if (tall) document.documentElement.style.height = document.body.style.height = '100%';
  if (tall) document.body.style.overflow = 'hidden';
  box.style.cssText = `width:10px;height:${tall ? 3000 : 24}px;background:${light ? 'rgb(240,240,242)' : 'rgb(28,28,30)'}`;
  if (asked.get('state') === 'arc') box.innerHTML = '<div style="width:24px;height:24px"><svg viewBox="0 0 32 32" width="100%" height="100%"><circle cx="16" cy="16" r="14" fill="none" stroke="rgb(113,113,122)" stroke-width="4" style="stroke-dasharray:80;stroke-dashoffset:60"/></svg></div>';
  if (asked.get('state') === 'fields') box.innerHTML = '<input type="checkbox" checked style="appearance:none;margin:0;width:10px;height:10px;display:block"><input type="password" value="two-sum" style="width:80px;display:block"><input value="Grace" style="width:80px;display:block">';
  document.body.appendChild(box);
  setTimeout(() => { box.style.width = asked.get('state') === 'filled' ? '60px' : '40px'; box.dataset.skin = asked.get('skin'); }, 150);
}
</script>"#;

#[test]
fn given_a_showcase_and_its_catalog_when_a_skin_is_captured_then_each_declared_state_is_on_disk_as_it_settled() {
    // Given a showcase on a device, and a catalog that declares two states of one item and an item without states.
    let s = browser_session("wf-design-capture-", &serve_page(SHOWCASE_PAGE));
    s.open("show", json!({ "renderMode": "plain" }));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[\n  { id: 'icon', group: 'basics', title: 'Icon', states: ['default', 'filled'] },\n  { id: 'text', group: 'basics', title: 'Text' },\n]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured.
    let ran = s.noun("design", &["capture", "--url", &s.base, "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "show"], &[]);

    // Then both states are named, and each is on disk as the tree it settled into with a screen shot beside it.
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let result = &line(&ran)["result"];
    assert_eq!((&result["skin"], &result["states"], &result["captured"]), (&json!("orca"), &json!(2), &json!(["icon.default", "icon.filled"])), "{result}");
    for (state, width) in [("default", 40), ("filled", 60)] {
        let tree: Value = serde_json::from_str(&std::fs::read_to_string(out.join(format!("icon.{state}.json"))).unwrap()).unwrap();
        assert_eq!((&tree["root"]["name"], &tree["root"]["width"]), (&json!("ShowcaseSpecimen"), &json!(width)), "{state}: the width it had once it stopped changing");
        assert!(std::fs::read(out.join(format!("icon.{state}.png"))).unwrap().starts_with(b"\x89PNG"), "{state}: a screen shot");
    }
}

#[test]
fn given_a_state_taller_than_the_screen_when_captured_then_its_picture_holds_the_whole_state() {
    // Given a showcase on a device, and a catalog whose one state is 3000 high on a page that does not scroll.
    let s = browser_session("wf-design-capture-tall-", &serve_page(SHOWCASE_PAGE));
    s.open("show", json!({ "renderMode": "plain" }));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'colors', group: 'basics', title: 'Colors', states: ['tall'] }]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured.
    let ran = s.noun("design", &["capture", "--url", &s.base, "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "show"], &[]);

    // Then the picture reaches the state's last row, at the screen's pixel density.
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let tree: Value = serde_json::from_str(&std::fs::read_to_string(out.join("colors.tall.json")).unwrap()).unwrap();
    let png = std::fs::read(out.join("colors.tall.png")).unwrap();
    let rows = u32::from_be_bytes(png[20..24].try_into().unwrap());
    let needed = (tree["origin"]["y"].as_f64().unwrap() + 3000.0) * tree["screen"]["dpr"].as_f64().unwrap();
    assert!(tree["screen"]["height"].as_f64().unwrap() < 3000.0, "the state is taller than the screen: {}", tree["screen"]);
    assert!(f64::from(rows) >= needed, "the picture is {rows} rows high, the state ends at row {needed}");
}

#[test]
fn given_a_ring_of_which_a_dashed_stroke_shows_one_arc_when_captured_then_the_arc_is_a_line_of_its_own_and_no_dash_is_left() {
    // Given a showcase whose state is a spinner's ring: a circle of radius 14 whose dashes leave the first 20 of its 88 units showing.
    let s = browser_session("wf-design-capture-arc-", &serve_page(SHOWCASE_PAGE));
    s.open("show", json!({ "renderMode": "plain" }));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'spinner', group: 'basics', title: 'Spinner', states: ['arc'] }]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured.
    let ran = s.noun("design", &["capture", "--url", &s.base, "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "show"], &[]);

    // Then the ring is written as the line of the arc that shows, from 3 o'clock to just short of 6, with no circle or dash left.
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let text = std::fs::read_to_string(out.join("spinner.arc.json")).unwrap();
    let (_, line) = text.split_once("d=\\\"").unwrap_or_else(|| panic!("no line in {text}"));
    let numbers: Vec<f64> = line.split_once("\\\"").unwrap().0.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter_map(|n| n.parse().ok()).collect();
    let (first, last) = ((numbers[0], numbers[1]), (numbers[numbers.len() - 2], numbers[numbers.len() - 1]));
    assert_eq!(first, (30.0, 16.0));
    // The browser measures a circle along its curves, so its 20 units end within a third of a unit of the true arc's.
    assert!((last.0 - 17.98).abs() < 0.3 && (last.1 - 29.86).abs() < 0.3, "the arc ends at {last:?}");
    assert!(!text.contains("<circle") && !text.contains("dash"), "{text}");
    // And the size the page gave as a share of its box is the box's own 24 points.
    assert!(text.contains("height=\\\"24\\\"") && text.contains("width=\\\"24\\\"") && !text.contains('%'), "{text}");
}

#[test]
fn given_a_checkbox_a_password_and_a_name_field_when_captured_then_only_what_each_shows_is_text() {
    // Given a showcase whose state holds a checked box with no look of its own, a password of seven characters and a name.
    let s = browser_session("wf-design-capture-fields-", &serve_page(SHOWCASE_PAGE));
    s.open("show", json!({ "renderMode": "plain" }));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'text-field', group: 'inputs', title: 'TextField', states: ['fields'] }]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured.
    let ran = s.noun("design", &["capture", "--url", &s.base, "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "show"], &[]);

    // Then the box's value is no text, the password is a dot for each character, and the name is itself.
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let tree: Value = serde_json::from_str(&std::fs::read_to_string(out.join("text-field.fields.json")).unwrap()).unwrap();
    fn said(layer: &Value, into: &mut Vec<String>) {
        into.extend(layer["characters"].as_str().map(String::from));
        layer["children"].as_array().into_iter().flatten().for_each(|child| said(child, into));
    }
    let mut texts = Vec::new();
    said(&tree["root"], &mut texts);
    assert_eq!(texts, ["\u{2022}".repeat(7), "Grace".to_string()], "{tree}");
}

#[test]
fn given_a_declared_state_the_showcase_never_shows_when_captured_then_the_run_fails_and_names_it() {
    // Given a showcase on a device, and a catalog whose second state shows no specimen.
    let s = browser_session("wf-design-capture-absent-", &serve_page(SHOWCASE_PAGE));
    s.open("show", json!({ "renderMode": "plain" }));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['default', 'absent'] }]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured, a state given 300 ms to show.
    let ran = s.noun("design", &["capture", "--url", &s.base, "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "show", "--timeout", "300"], &[]);

    // Then it fails naming the state that never showed, with the one before it already on disk.
    assert_eq!(ran.exit_code, 1, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(line(&ran)["error"], "icon.absent: no ShowcaseSpecimen showed within 300 ms");
    assert!(out.join("icon.default.json").exists());
}

#[test]
fn given_a_web_export_on_disk_when_a_skin_is_captured_from_it_then_the_run_serves_the_showcase_route_itself() {
    // Given a device that shows some other page, and an export whose showcase route is the showcase page.
    let s = browser_session("wf-design-capture-export-", &serve_page("<!doctype html><title>elsewhere</title>"));
    s.open("show", json!({ "renderMode": "plain" }));
    let export = s.root.path().join("dist");
    std::fs::create_dir_all(&export).unwrap();
    std::fs::write(export.join("showcase.html"), SHOWCASE_PAGE).unwrap();
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['default', 'filled'] }]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured from the export, no address given.
    let ran = s.noun("design", &["capture", "--export", &at(&export), "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "show"], &[]);

    // Then both states are captured from the page the run served.
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(line(&ran)["result"]["captured"], json!(["icon.default", "icon.filled"]));
    let tree: Value = serde_json::from_str(&std::fs::read_to_string(out.join("icon.filled.json")).unwrap()).unwrap();
    assert_eq!(tree["root"]["width"], json!(60));
}

#[test]
fn given_an_export_and_a_record_when_the_library_is_checked_with_no_session_open_then_each_recorded_skin_is_captured_and_compared_in_both_appearances_and_no_session_is_left() {
    // Given an export whose showcase route is the showcase page, a catalog of two states, and a record of two skins:
    // one state of orca recorded from another drawing, nothing recorded for rn. No device is open.
    let s = browser_session("wf-design-stale-export-", &serve_page("<!doctype html><title>elsewhere</title>"));
    let export = s.root.path().join("dist");
    std::fs::create_dir_all(&export).unwrap();
    std::fs::write(export.join("showcase.html"), SHOWCASE_PAGE).unwrap();
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['default', 'filled'] }]").unwrap();
    let record = s.root.path().join("fingerprints.json");
    std::fs::write(&record, r#"{ "threshold": 0.01, "skins": { "orca": { "icon.default": "0000000000000000" }, "rn": {} } }"#).unwrap();
    let at = |path: &std::path::Path| path.display().to_string();

    // When the library is checked against the export.
    let ran = s.noun("design", &["stale", "--export", &at(&export), "--catalog", &at(&catalog), "--fingerprints", &at(&record)], &[]);

    // Then each recorded skin is captured and compared with its record,
    assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
    let result = &line(&ran)["result"];
    let orca = json!({ "skin": "orca", "scheme": "dark", "states": 2, "stale": ["icon.default"], "new": ["icon.filled"], "gone": [] });
    let unrecorded = |skin: &str, scheme: &str| json!({ "skin": skin, "scheme": scheme, "states": 2, "stale": [], "new": ["icon.default", "icon.filled"], "gone": [] });
    // in dark and then in light, of which nothing is recorded,
    let all = json!([orca, unrecorded("rn", "dark"), unrecorded("orca", "light"), unrecorded("rn", "light")]);
    assert_eq!((&result["skins"], &result["behind"]), (&all, &json!(8)), "{result}");
    // and the session the check opened is closed again.
    assert_eq!(line(&s.noun("browser", &["list-devices"], &[]))["result"]["devices"], json!([]));
}

#[test]
fn given_a_library_recorded_from_an_export_when_a_source_changes_then_the_source_check_says_so_without_a_browser() {
    // Given an export, a catalog of one state, and a record that names a source root and one skin.
    let s = browser_session("wf-design-stale-sources-", &serve_page("<!doctype html><title>elsewhere</title>"));
    let (export, sources) = (s.root.path().join("dist"), s.root.path().join("skin-src"));
    std::fs::create_dir_all(&export).unwrap();
    std::fs::create_dir_all(&sources).unwrap();
    std::fs::write(export.join("showcase.html"), SHOWCASE_PAGE).unwrap();
    std::fs::write(sources.join("Button.tsx"), "export const Button = 1;").unwrap();
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['default'] }]").unwrap();
    let record = s.root.path().join("fingerprints.json");
    let at = |path: &std::path::Path| path.display().to_string();
    std::fs::write(&record, json!({ "threshold": 0.01, "skins": { "orca": {} }, "sources": { "roots": [at(&sources)] } }).to_string()).unwrap();
    let check = || line(&s.noun("design", &["stale", "--sources", "--fingerprints", &at(&record)], &[]))["result"]["sources"].clone();

    // When the library is recorded from the export, and a source changes after that.
    let before = check();
    let recorded = s.noun("design", &["stale", "--export", &at(&export), "--catalog", &at(&catalog), "--fingerprints", &at(&record), "--write"], &[]);
    assert_eq!(recorded.exit_code, 0, "{}{}", recorded.stdout, recorded.stderr);
    let unchanged = check();
    std::fs::write(sources.join("Button.tsx"), "export const Button = 2;").unwrap();
    let changed = check();

    // Then the sources read as changed until the record is written, unchanged after it, and changed again after the edit.
    assert_eq!((&before["changed"], &before["recorded"]), (&json!(true), &json!(null)), "{before}");
    assert_eq!((&unchanged["changed"], &unchanged["files"]), (&json!(false), &json!(1)), "{unchanged}");
    assert_eq!((&changed["changed"], &changed["recorded"]), (&json!(true), &unchanged["hash"]), "{changed}");
}

#[test]
fn given_a_showcase_that_follows_the_scheme_in_its_link_when_captured_in_the_light_scheme_then_the_states_are_the_light_ones() {
    // Given a showcase on a device whose specimen is light only where the link asks for it.
    let s = browser_session("wf-design-capture-scheme-", &serve_page(SHOWCASE_PAGE));
    s.open("show", json!({ "renderMode": "plain" }));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['default'] }]").unwrap();
    let at = |path: &std::path::Path| path.display().to_string();
    let fill = |out: &std::path::Path, scheme: &[&str]| {
        let mut args = vec!["capture", "--url", &s.base, "--skin", "orca", "--device", "show"];
        let (out_arg, catalog_arg) = (at(out), at(&catalog));
        args.extend(["--out", &out_arg, "--catalog", &catalog_arg]);
        args.extend(scheme);
        let ran = s.noun("design", &args, &[]);
        assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
        let tree: Value = serde_json::from_str(&std::fs::read_to_string(out.join("icon.default.json")).unwrap()).unwrap();
        tree["root"]["fill"]["hex"].clone()
    };

    // When the skin is captured without a scheme, and in the light one.
    let (plain, light) = (fill(&s.root.path().join("plain"), &[]), fill(&s.root.path().join("light"), &["--scheme", "light"]));

    // Then the first is the page as it comes and the second the light one.
    assert_eq!((plain, light), (json!("#1c1c1e"), json!("#f0f0f2")));
}

#[test]
fn given_no_session_and_a_state_that_follows_the_browser_when_a_skin_is_captured_in_each_appearance_then_the_run_shows_it_in_a_session_of_its_own_and_leaves_none() {
    // Given an export whose one state is coloured by the browser's colour scheme, not by the link. No device is open.
    let s = browser_session("wf-design-capture-own-", &serve_page("<!doctype html><title>elsewhere</title>"));
    let export = s.root.path().join("dist");
    std::fs::create_dir_all(&export).unwrap();
    std::fs::write(export.join("showcase.html"), SHOWCASE_PAGE).unwrap();
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['system'] }]").unwrap();
    let at = |path: &std::path::Path| path.display().to_string();
    let fill = |scheme: &str| {
        let out = s.root.path().join(scheme);
        let ran = s.noun("design", &["capture", "--export", &at(&export), "--skin", "orca", "--scheme", scheme, "--out", &at(&out), "--catalog", &at(&catalog)], &[]);
        assert_eq!(ran.exit_code, 0, "{}{}", ran.stdout, ran.stderr);
        let tree: Value = serde_json::from_str(&std::fs::read_to_string(out.join("icon.system.json")).unwrap()).unwrap();
        tree["root"]["fill"]["hex"].clone()
    };

    // When the skin is captured in the dark and in the light appearance, no session named.
    let (dark, light) = (fill("dark"), fill("light"));

    // Then each capture shows the state as a browser of that colour scheme shows it,
    assert_eq!((dark, light), (json!("#1c1c1e"), json!("#f0f0f2")));
    // and no session is left open.
    assert_eq!(line(&s.noun("browser", &["list-devices"], &[]))["result"]["devices"], json!([]));
}

#[test]
fn given_a_session_that_frames_the_page_as_a_phone_when_a_skin_is_captured_in_it_then_the_run_ends_and_names_the_plain_session() {
    // Given a showcase on a device that draws a phone around the page.
    let s = browser_session("wf-design-capture-framed-", &serve_page(SHOWCASE_PAGE));
    s.open("framed", json!({}));
    let catalog = s.root.path().join("catalog.ts");
    std::fs::write(&catalog, "[{ id: 'icon', group: 'basics', title: 'Icon', states: ['default'] }]").unwrap();
    let out = s.root.path().join("orca-dark");
    let at = |path: &std::path::Path| path.display().to_string();

    // When the skin is captured in that session.
    let ran = s.noun("design", &["capture", "--url", &s.base, "--skin", "orca", "--out", &at(&out), "--catalog", &at(&catalog), "--device", "framed"], &[]);

    // Then the run fails before any state and says how to open a session of the page alone.
    assert_ne!(ran.exit_code, 0, "{}", ran.stdout);
    let answer = line(&ran);
    assert!(answer["error"].as_str().unwrap().starts_with("the session shows the page inside a phone frame"), "{answer}");
    assert!(answer["next"].as_str().unwrap().contains("wf browser start-device --plain"), "{answer}");
}
