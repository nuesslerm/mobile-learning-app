//! `wf design`: the Figma half of the library generator. `script` packs captured layer trees (`wf browser layers --out`)
//! into Plugin API scripts for the Figma connector to run; nothing here talks to Figma.
pub(crate) mod screen;
pub(crate) mod tokens;

use crate::domain::library::tree::{arranging, drawn, drawn_placed, pairs, Arranged, State};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use wf_kit::args::{parse_spec, Positional, Spec};

const BUILD: &str = include_str!("build.mts");
pub(crate) const SPEC: Spec = Spec { values: &["layers", "light", "skin", "page", "font", "out", "max-chars", "fingerprints"], flags: &["bind", "arrange"], positional: Positional::None, ..Spec::NONE };
const COVERAGE_SPEC: Spec = Spec { values: &["contract", "showcase"], positional: Positional::None, ..Spec::NONE };
const STALE_SPEC: Spec = Spec { values: &["layers", "export", "skin", "fingerprints", "out", "catalog", "timeout"], flags: &["write", "sources"], positional: Positional::None, ..Spec::NONE };

const CONTRACT: &str = "frontend/libraries/skin/src/ports/Skin.ts";
const SHOWCASE: &str = "frontend/libraries/skin/src/core/showcase/items";

/// Where the fingerprints of what Figma was last drawn from are kept, with the fidelity threshold beside them.
const FINGERPRINTS: &str = "frontend/libraries/skin/figma/fingerprints.json";

/// The Figma connector takes 50,000 characters of code a call; the rest is headroom.
const MAX_CHARS: usize = 45_000;

pub(crate) struct Failure {
    pub(crate) error: String,
    pub(crate) next: &'static str,
}

pub(crate) fn failed(error: impl Into<String>, next: &'static str) -> Failure {
    Failure { error: error.into(), next }
}

/// `compact-icon-button.default.json` as its item and state.
pub(crate) fn states(dir: &Path) -> Result<Vec<State>, Failure> {
    let listing = std::fs::read_dir(dir).map_err(|e| failed(format!("cannot read {}: {e}", dir.display()), "give --layers the directory wf browser layers --out wrote to"))?;
    let mut files: Vec<_> = listing.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let Some((item, state)) = stem.split_once('.') else {
            return Err(failed(format!("{} is not named <item>.<state>.json", file.display()), "name each capture after its showcase item and state"));
        };
        let text = std::fs::read_to_string(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), "capture it again with wf browser layers --out"))?;
        let capture: Value = serde_json::from_str(&text).map_err(|e| failed(format!("{} is not JSON: {e}", file.display()), "capture it again with wf browser layers --out"))?;
        if !capture["root"].is_object() {
            return Err(failed(format!("{} has no root layer", file.display()), "capture it again with wf browser layers --out"));
        }
        out.push(State { item: item.into(), state: state.into(), capture });
    }
    if out.is_empty() {
        return Err(failed(format!("no <item>.<state>.json in {}", dir.display()), "capture the showcase states first: wf browser layers --id ShowcaseSpecimen --out <dir>/<item>.<state>.json"));
    }
    Ok(out)
}

/// A script as the JavaScript Figma runs: types blanked out, then the blank lines and comments that leaves dropped.
pub(crate) fn runnable(source: &str) -> Result<String, Failure> {
    let js = harness_browser::driver::page_script(source).map_err(|e| failed(e, "put Node 22.13 or later on the PATH, or name it in WF_NODE"))?;
    Ok(js.lines().map(str::trim_end).filter(|line| !line.is_empty() && !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n"))
}

/// The first text of a layer tree, as the font family the page set it in.
fn text_family(layer: &Value) -> Option<&str> {
    layer["font"]["family"].as_str().or_else(|| layer["children"].as_array()?.iter().find_map(text_family))
}

/// The Figma font for what the captures were set in: the system font is SF Pro there, and no text at all is Inter.
fn family(all: &[State]) -> String {
    match all.iter().find_map(|state| text_family(&state.capture["root"])) {
        Some("-apple-system" | "system-ui" | "BlinkMacSystemFont") => "SF Pro".into(),
        Some(named) => named.into(),
        None => "Inter".into(),
    }
}

pub(crate) fn script(p: &wf_kit::args::Parsed) -> Result<Value, Failure> {
    let usage = "wf design script --layers <dir> [--light <dir> [--bind] | --arrange] --skin <id> --out <dir>";
    let (Some(layers), Some(skin), Some(out)) = (p.val("layers"), p.val("skin"), p.val("out")) else {
        return Err(failed("want --layers <dir>, --skin <id> and --out <dir>", usage));
    };
    let page = p.val("page").unwrap_or("Library (generated)");
    let max: usize = match p.val("max-chars").map(str::parse) {
        None => MAX_CHARS,
        Some(Ok(n)) => n,
        Some(Err(_)) => return Err(failed("--max-chars wants a whole number", usage)),
    };
    let all = states(Path::new(layers))?;
    let mut both = match p.val("light") {
        Some(dir) => Some(pairs(&all, states(Path::new(dir))?).map_err(|e| failed(e, "capture both appearances from one export: wf design capture --scheme dark, then --scheme light"))?),
        None if p.flag("bind") => return Err(failed("--bind wants --light <dir>: it binds paints to the pairs of both appearances", usage)),
        None => None,
    };
    if let (Some(both), true) = (both.as_mut(), p.flag("bind")) {
        let recorded = record(p, usage)?.1;
        let drawn = |s: &&State| recorded["skins"][skin][format!("{}.{}", s.item, s.state)] == json!(fingerprint(s, skin));
        both.bound = all.iter().filter(drawn).map(|s| format!("{}.{}", s.item, s.state)).collect();
    }
    let key = |s: &State| format!("{}.{}", s.item, s.state);
    let arranged: Arranged = match (p.flag("arrange"), p.flag("bind")) {
        (true, true) => return Err(failed("--arrange and --bind are two runs: one switches auto-layout on, the other binds paints", usage)),
        (true, false) => {
            let recorded = record(p, usage)?.1;
            // Held as captured: drawn from this capture, with its layouts or before layouts were carried.
            let held = |s: &&State| [drawn(s, skin), drawn_placed(s, skin)].iter().any(|text| recorded["skins"][skin][key(s)] == json!(hashed(text)));
            all.iter().filter(held).map(key).collect()
        }
        (false, _) => Arranged::new(),
    };
    let font = p.val("font").map_or_else(|| family(&all), str::to_string);
    let js = runnable(BUILD)?;
    let call = |data: &Value| format!("{js}\nreturn await buildLibrary({data});\n");
    let dpr = all.first().and_then(|state| state.capture["screen"]["dpr"].as_f64()).unwrap_or(1.0);
    let room = max.checked_sub(call(&json!({ "page": page, "font": font, "skin": skin, "dpr": dpr })).len()).ok_or_else(|| failed(format!("--max-chars {max} is less than the builder itself"), usage))?;
    let parts = arranging(&all, skin, room, both.as_ref(), &arranged).map_err(|e| failed(e, "raise --max-chars, or capture fewer states of that item"))?;
    std::fs::create_dir_all(out).map_err(|e| failed(format!("cannot create {out}: {e}"), "give --out a directory that can be written"))?;
    let (mut scripts, mut skipped, mut colours) = (Vec::new(), Vec::new(), std::collections::BTreeSet::new());
    for (i, part) in parts.into_iter().enumerate() {
        let mut data = part.data;
        colours.extend(data["colours"].as_array().into_iter().flatten().filter_map(|pair| pair[0].as_str().map(str::to_string)));
        data["page"] = json!(page);
        data["font"] = json!(font);
        data["skin"] = json!(skin);
        data["dpr"] = json!(dpr);
        let text = call(&data);
        let path = Path::new(out).join(format!("{skin}-{:02}.js", i + 1));
        std::fs::write(&path, &text).map_err(|e| failed(format!("cannot write {}: {e}", path.display()), "give --out a directory that can be written"))?;
        scripts.push(json!({ "path": path, "chars": text.chars().count(), "sets": part.sets }));
        skipped.extend(part.skipped);
    }
    let mut result = json!({ "scripts": scripts, "states": all.len(), "skin": skin, "page": page, "font": font, "skipped": skipped });
    if p.flag("arrange") {
        result["arranged"] = json!(all.iter().map(key).filter(|key| arranged.contains(key)).collect::<Vec<_>>());
    }
    if let Some(both) = both {
        result["colours"] = json!(colours);
        result["bound"] = json!(all.iter().map(|s| format!("{}.{}", s.item, s.state)).filter(|key| both.bound.contains(key)).collect::<Vec<_>>());
    }
    Ok(result)
}

fn hashed(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

fn fingerprint(state: &State, skin: &str) -> String {
    hashed(&drawn(state, skin))
}

/// The record of what Figma was drawn from, or an empty one at the default threshold when there is none yet.
pub(crate) fn record(p: &wf_kit::args::Parsed, usage: &'static str) -> Result<(std::path::PathBuf, Value), Failure> {
    let file = p.val("fingerprints").map(std::path::PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(FINGERPRINTS));
    let stored = match std::fs::read_to_string(&file) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| failed(format!("{} is not JSON: {e}", file.display()), "restore the file from git"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({ "threshold": 0.01, "skins": {} }),
        Err(e) => return Err(failed(format!("cannot read {}: {e}", file.display()), usage)),
    };
    Ok((file, stored))
}

/// Folders under a source root that hold no source of the render.
const NOT_SOURCES: [&str; 4] = ["__tests__", "testing", "node_modules", "dist"];

/// One hash over every source file under the roots, tests and build output aside, and how many files that is. A file counts
/// by its path under its root, so the hash is the same on every machine.
fn source_hash(roots: &[std::path::PathBuf]) -> Result<(String, usize), Failure> {
    let mut files = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        let mut open = vec![root.clone()];
        while let Some(dir) = open.pop() {
            let listing = std::fs::read_dir(&dir).map_err(|e| failed(format!("cannot read {}: {e}", dir.display()), "name folders that exist in the record's sources.roots"))?;
            for path in listing.filter_map(Result::ok).map(|entry| entry.path()) {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if path.is_dir() {
                    if !NOT_SOURCES.contains(&name) {
                        open.push(path);
                    }
                } else if !name.contains(".test.") {
                    let under = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                    let bytes = std::fs::read(&path).map_err(|e| failed(format!("cannot read {}: {e}", path.display()), "wf design stale --sources"))?;
                    files.push((format!("{index}/{under}"), bytes));
                }
            }
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    for (name, bytes) in &files {
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update(Sha256::digest(bytes));
    }
    Ok((hash.finalize().iter().take(8).map(|byte| format!("{byte:02x}")).collect(), files.len()))
}

/// One skin's captures against its record: which states differ, are not recorded, or are recorded and no longer captured.
fn behind(stored: &mut Value, skin: &str, layers: &Path, write: bool) -> Result<Value, Failure> {
    let all = states(layers)?;
    let now: Map<String, Value> = all.iter().map(|s| (format!("{}.{}", s.item, s.state), json!(fingerprint(s, skin)))).collect();
    let before = stored["skins"][skin].as_object().cloned().unwrap_or_default();
    let changed: Vec<&String> = now.iter().filter(|(name, print)| before.get(*name).is_some_and(|old| old != *print)).map(|(name, _)| name).collect();
    let new: Vec<&String> = now.keys().filter(|name| !before.contains_key(*name)).collect();
    let gone: Vec<&String> = before.keys().filter(|name| !now.contains_key(*name)).collect();
    let result = json!({ "skin": skin, "states": all.len(), "stale": changed, "new": new, "gone": gone });
    if write {
        stored["skins"][skin] = Value::Object(now);
    }
    Ok(result)
}

/// Every recorded skin, or the one named, captured from the export and compared with its record.
fn behind_in_export(p: &wf_kit::args::Parsed, stored: &mut Value, export: &str, write: bool) -> Result<Value, Failure> {
    let recorded = || stored["skins"].as_object().map(|skins| skins.keys().cloned().collect()).unwrap_or_default();
    let skins: Vec<String> = p.val("skin").map_or_else(recorded, |one| vec![one.to_string()]);
    if skins.is_empty() {
        return Err(failed("the record names no skin", "name the skin to capture with --skin <id>"));
    }
    let kept = p.val("out").map(std::path::PathBuf::from);
    let out = kept.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("wf-design-stale-{}", std::process::id())));
    let captured = crate::infrastructure::showcase::capture::capture_skins(p, export, &skins, &out);
    let compared = captured.and_then(|()| skins.iter().map(|skin| behind(stored, skin, &out.join(skin), write)).collect::<Result<Vec<Value>, Failure>>());
    if kept.is_none() {
        let _ = std::fs::remove_dir_all(&out);
    }
    let compared = compared?;
    let count = |skin: &Value| ["stale", "new", "gone"].iter().map(|key| skin[*key].as_array().map_or(0, Vec::len)).sum::<usize>();
    Ok(json!({ "behind": compared.iter().map(count).sum::<usize>(), "skins": compared }))
}

/// Whether the record's source roots hash as they did when the library was recorded; nothing when it names no roots.
fn sources(stored: &Value) -> Result<Option<Value>, Failure> {
    let repo = wf_kit::root::repo_root();
    let roots: Vec<std::path::PathBuf> = stored["sources"]["roots"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|root| repo.join(root)).collect();
    if roots.is_empty() {
        return Ok(None);
    }
    let (hash, files) = source_hash(&roots)?;
    let recorded = &stored["sources"]["hash"];
    Ok(Some(json!({ "changed": *recorded != json!(hash), "hash": hash, "recorded": recorded, "files": files })))
}

fn stale(p: &wf_kit::args::Parsed) -> Result<Value, Failure> {
    let usage = "wf design stale --export <dir> [--skin <id>], wf design stale --layers <dir> --skin <id>, or wf design stale --sources";
    let (file, mut stored) = record(p, usage)?;
    let write = p.flag("write");
    let mut result = match (p.val("layers"), p.val("export"), p.val("skin")) {
        (None, None, None) if p.flag("sources") && !write => json!({}),
        (Some(layers), None, Some(skin)) => behind(&mut stored, skin, Path::new(layers), write)?,
        (None, Some(export), _) => behind_in_export(p, &mut stored, export, write)?,
        _ => return Err(failed("want --export <dir>, --layers <dir> with --skin <id>, or --sources alone", usage)),
    };
    match sources(&stored)? {
        Some(report) => {
            // Only a record of every skin speaks for the sources as a whole.
            if write && p.val("export").is_some() && p.val("skin").is_none() {
                stored["sources"]["hash"] = report["hash"].clone();
            }
            result["sources"] = report;
        }
        None if p.flag("sources") => return Err(failed(format!("{} names no sources.roots", file.display()), "list the folders the showcase is rendered from under sources.roots")),
        None => {}
    }
    result["fingerprints"] = json!(file);
    result["written"] = json!(write);
    if write {
        let text = serde_json::to_string_pretty(&stored).map_err(|e| failed(e.to_string(), usage))?;
        let saved = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, text + "\n"));
        saved.map_err(|e| failed(format!("cannot write {}: {e}", file.display()), "give --fingerprints a file that can be written"))?;
    }
    Ok(result)
}

/// A member is shown when a showcase item's source names it as `skin.<Member>`, the one way the items reach the skin.
fn coverage(p: &wf_kit::args::Parsed) -> Result<Value, Failure> {
    let usage = "wf design coverage";
    let root = wf_kit::root::repo_root();
    let contract = p.val("contract").map(std::path::PathBuf::from).unwrap_or_else(|| root.join(CONTRACT));
    let showcase = p.val("showcase").map(std::path::PathBuf::from).unwrap_or_else(|| root.join(SHOWCASE));
    let text = std::fs::read_to_string(&contract).map_err(|e| failed(format!("cannot read {}: {e}", contract.display()), usage))?;
    let body = text.split_once("export interface Skin {").and_then(|(_, rest)| rest.split_once("\n}")).map(|(body, _)| body);
    let body = body.ok_or_else(|| failed(format!("{} declares no `export interface Skin`", contract.display()), usage))?;
    let member = regex::Regex::new(r"(?m)^\s+([A-Z]\w*)\??:").expect("a fixed pattern");
    let members: Vec<&str> = member.captures_iter(body).map(|found| found.get(1).map_or("", |name| name.as_str())).collect();
    let used = regex::Regex::new(r"\bskin\.([A-Z]\w*)").expect("a fixed pattern");
    let listing = std::fs::read_dir(&showcase).map_err(|e| failed(format!("cannot read {}: {e}", showcase.display()), usage))?;
    let mut shown = std::collections::BTreeSet::new();
    for file in listing.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|x| x == "tsx")) {
        let source = std::fs::read_to_string(&file).map_err(|e| failed(format!("cannot read {}: {e}", file.display()), usage))?;
        shown.extend(used.captures_iter(&source).filter_map(|found| found.get(1)).map(|name| name.as_str().to_string()));
    }
    let missing: Vec<&str> = members.iter().copied().filter(|name| !shown.contains(*name)).collect();
    Ok(json!({ "members": members.len(), "shown": members.len() - missing.len(), "missing": missing }))
}

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    let (command, outcome, next) = match verb.as_str() {
        "script" => ("design script", script(&parse_spec(rest, &SPEC)?), "run each script in order through the Figma connector's use_figma"),
        "coverage" => ("design coverage", coverage(&parse_spec(rest, &COVERAGE_SPEC)?), "give a missing member a showcase item with declared states before a screen that uses it is drawn"),
        "stale" => ("design stale", stale(&parse_spec(rest, &STALE_SPEC)?), "redraw the stale and new states in Figma (wf design script), then record them with --write"),
        "sheet" => ("design sheet", crate::infrastructure::showcase::fidelity::sheet(&parse_spec(rest, &crate::infrastructure::showcase::fidelity::SHEET_SPEC)?), "run the script through use_figma and save its answer, screenshot the node it names as `sheet` at its full size, then wf design fidelity"),
        "fidelity" => ("design fidelity", crate::infrastructure::showcase::fidelity::fidelity(&parse_spec(rest, &crate::infrastructure::showcase::fidelity::FIDELITY_SPEC)?), "look at a failed state's two crops (--out) before changing the builder"),
        "capture" => ("design capture", crate::infrastructure::showcase::capture::capture(&parse_spec(rest, &crate::infrastructure::showcase::capture::SPEC)?), "wf design stale --layers <the directory> --skin <the skin> says which of them Figma is behind on"),
        "undeclared" => ("design undeclared", crate::infrastructure::showcase::reach::reach(&parse_spec(rest, &crate::infrastructure::showcase::reach::SPEC)?), "declare each reported screen as a state of its showcase item (catalog.ts and the item), or leave it: nothing fails on this list"),
        "screen" => ("design screen", crate::infrastructure::figma::screen::screen(&parse_spec(rest, &crate::infrastructure::figma::screen::SCREEN_SPEC)?), "run the script through use_figma and save its answer as it is, then wf design layout once per skin"),
        "layout" => ("design layout", crate::infrastructure::figma::screen::layout(&parse_spec(rest, &crate::infrastructure::figma::screen::LAYOUT_SPEC)?), "a defect inside an instance is the library's: fix the capture or the builder and redraw; one between instances is the screen's"),
        "tokens" => ("design tokens", crate::infrastructure::figma::tokens::tokens(&parse_spec(rest, &crate::infrastructure::figma::tokens::SPEC)?), "run the script through use_figma: once for the library page, once more with --page for each page of screens"),
        _ => return None,
    };
    Some(match outcome {
        Ok(result) => {
            let code = i32::from(result["pass"] == json!(false));
            println!("{}", json!({ "ok": true, "command": command, "result": result, "next": next }));
            code
        }
        Err(Failure { error, next }) => {
            println!("{}", json!({ "ok": false, "command": command, "error": error, "next": next }));
            1
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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

        // And each paint is bound to its colour, opaque itself: the fill, the border, the label and the icon's line
        let badge = ran[2][0]["children"].as_array().unwrap().iter().find(|set| set["name"] == "Badge").cloned().unwrap_or_default()["children"][0].clone();
        let bound = |paint: &Value| (paint["boundVariables"]["color"]["id"].clone(), paint["opacity"].clone());
        assert_eq!(bound(&badge["fills"][0]), (held("orca/colors/bgRaised")["id"].clone(), json!(1)));
        assert_eq!(bound(&badge["strokes"][0]), (held("orca/unnamed/ffffff-50_000000-50")["id"].clone(), json!(1)));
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
        assert!(text.chars().count() < MAX_CHARS && !text.contains("interface "), "types are gone and it fits");

        // And the first run draws one set on the named page, on the capture's backdrop, a variant per state
        let (first, second, page) = (&ran[0], &ran[1], &ran[2][0]);
        let set = &page["children"][0];
        assert_eq!((&page["name"], &set["type"], &set["name"]), (&json!("Library (generated)"), &json!("COMPONENT_SET"), &json!("SearchPill")));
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
    fn given_source_roots_when_a_source_changes_then_their_hash_changes_and_a_test_or_a_build_output_changes_nothing() {
        // Given a root with one source, a test beside it and a build output under it
        let dir = std::env::temp_dir().join(format!("wf-design-sources-{}", std::process::id()));
        let root = dir.join("src");
        std::fs::create_dir_all(root.join("__tests__")).unwrap();
        std::fs::create_dir_all(root.join("dist")).unwrap();
        std::fs::write(root.join("Button.tsx"), "export const Button = 1;").unwrap();
        std::fs::write(root.join("Button.test.tsx"), "test 1").unwrap();
        std::fs::write(root.join("__tests__/row.flow.test.tsx"), "test 2").unwrap();
        std::fs::write(root.join("dist/Button.js"), "built 1").unwrap();
        let hashed = || source_hash(std::slice::from_ref(&root)).map_err(|f| f.error).unwrap();
        let before = hashed();

        // When the tests and the build output change, and then the source
        std::fs::write(root.join("Button.test.tsx"), "test 3").unwrap();
        std::fs::write(root.join("__tests__/row.flow.test.tsx"), "test 4").unwrap();
        std::fs::write(root.join("dist/Button.js"), "built 2").unwrap();
        let after_tests = hashed();
        std::fs::write(root.join("Button.tsx"), "export const Button = 2;").unwrap();
        let after_source = hashed();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then only the source is counted, and only its change moves the hash
        assert_eq!((before.1, &after_tests), (1, &before));
        assert_ne!(after_source.0, before.0);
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
    fn given_a_contract_and_showcase_items_when_coverage_is_asked_then_the_members_no_item_shows_are_listed() {
        // Given a contract of three members and one showcase item that draws two of them
        crate::register_help();
        let dir = std::env::temp_dir().join(format!("wf-design-coverage-{}", std::process::id()));
        let items = dir.join("items");
        std::fs::create_dir_all(&items).unwrap();
        let contract = dir.join("Skin.ts");
        std::fs::write(&contract, "export interface Other {\n  Hidden: ComponentType<object>;\n}\nexport interface Skin {\n  /** A label. */\n  Badge: ComponentType<BadgeProps>;\n  Chip?: ComponentType<ChipProps>;\n  Spinner: ComponentType<object>;\n}\n").unwrap();
        std::fs::write(items.join("basics.tsx"), "function A() { const skin = useSkin(); return <skin.Badge><skin.Chip /></skin.Badge>; }").unwrap();

        // When coverage is asked
        let args: Vec<String> = ["--contract", contract.to_str().unwrap(), "--showcase", items.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let answer = coverage(&parse_spec(&args, &COVERAGE_SPEC).unwrap()).map_err(|f| f.error).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        // Then only the member no item draws is missing
        assert_eq!(answer, json!({ "members": 3, "shown": 2, "missing": ["Spinner"] }));
    }
}
