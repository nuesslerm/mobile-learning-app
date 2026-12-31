//! `wf ci compiler-output <bundle>`: what Tamagui's compiler left in an iOS bundle exported without bytecode
//! (`expo export --platform ios --no-bytecode`), counted as call sites in the JavaScript. A report, never a gate: the counts go to
//! stdout as JSON, to the job's log as one event line (the run comment reads it) and to `CI_METRIC` as `ci.compiler.output`.
use serde_json::json;
use std::path::{Path, PathBuf};
use ci_database::ci_metrics::{event, Gauges};
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["skin", "map"], positional: Positional::Exactly(1), ..Spec::NONE };

/// The counts of one bundle. A stack the compiler could not flatten is still a call of `XStack` or `YStack`; a flattened
/// element left a style built once (`._??(`) and, where it reads the theme, a view bound to it (`_withStableStyle(`).
#[derive(Debug, PartialEq)]
pub(crate) struct Output {
    pub runtime_xstack: usize,
    pub runtime_ystack: usize,
    pub hoisted_styles: usize,
    pub stable_style_views: usize,
    pub bundle_bytes: usize,
}

pub(crate) fn count(js: &str) -> Output {
    let of = |needle: &str| js.matches(needle).count();
    Output {
        runtime_xstack: of(".XStack,{"),
        runtime_ystack: of(".YStack,{"),
        hoisted_styles: of("._??("),
        stable_style_views: of("_withStableStyle("),
        bundle_bytes: js.len(),
    }
}

/// The source files that still call `XStack` or `YStack` at runtime, most first: the map says which file each call came from.
pub(crate) fn leftovers(js: &str, map: &sourcemap::SourceMap) -> Vec<(String, usize)> {
    let mut tally: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (line, text) in js.lines().enumerate() {
        for needle in [".XStack,{", ".YStack,{"] {
            for (column, _) in text.match_indices(needle) {
                let file = map.lookup_token(line as u32, column as u32).and_then(|t| t.get_source()).unwrap_or("unmapped");
                *tally.entry(file.to_string()).or_default() += 1;
            }
        }
    }
    let mut rows: Vec<(String, usize)> = tally.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows
}

/// The bundle of an export directory is its largest `.js` file; a file is taken as it is.
fn bundle_of(path: &Path) -> Result<PathBuf, String> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    let mut found: Vec<(u64, PathBuf)> = Vec::new();
    let mut pending = vec![path.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
            let (at, meta) = (entry.path(), entry.metadata().map_err(|e| e.to_string())?);
            if meta.is_dir() {
                pending.push(at);
            } else if at.extension().is_some_and(|x| x == "js") {
                found.push((meta.len(), at));
            }
        }
    }
    found.into_iter().max_by_key(|(size, _)| *size).map(|(_, at)| at).ok_or_else(|| format!("{}: no .js file in the export", path.display()))
}

pub fn run(args: &[String]) -> Option<i32> {
    let p = parse_spec(args, &SPEC)?;
    let skin = p.val("skin").unwrap_or("tamagui").to_string();
    let read = bundle_of(Path::new(&p.positional[0])).and_then(|at| match std::fs::read_to_string(&at) {
        Ok(js) => Ok((at, js)),
        Err(e) => Err(format!("{}: {e}", at.display())),
    });
    let (at, js) = match read {
        Ok(found) => found,
        Err(why) => {
            println!("{}", json!({ "ok": false, "error": why, "next": "pass the directory of `expo export --platform ios --no-bytecode`, or its .js bundle" }));
            return Some(1);
        }
    };
    let out = count(&js);
    let map_path = p.val("map").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}.map", at.display())));
    let left: Vec<serde_json::Value> = std::fs::read(&map_path)
        .ok()
        .and_then(|raw| match sourcemap::decode_slice(&raw).ok()? {
            sourcemap::DecodedMap::Regular(map) => Some(map),
            sourcemap::DecodedMap::Index(index) => index.flatten().ok(),
            sourcemap::DecodedMap::Hermes(_) => None,
        })
        .map(|map| leftovers(&js, &map).into_iter().take(25).map(|(file, stacks)| json!({ "file": file, "stacks": stacks })).collect())
        .unwrap_or_default();
    let measures = [
        ("runtime_xstack", out.runtime_xstack),
        ("runtime_ystack", out.runtime_ystack),
        ("hoisted_styles", out.hoisted_styles),
        ("stable_style_views", out.stable_style_views),
        ("bundle_bytes", out.bundle_bytes),
    ];
    let mut fields: Vec<(&str, String)> = vec![("skin", skin.clone())];
    fields.extend(measures.iter().map(|(name, value)| (*name, value.to_string())));
    event("info", "compiler.output", &fields);
    let mut gauges = Gauges::new();
    for (name, value) in measures {
        gauges.set("ci.compiler.output", &skin, name, value as f64);
    }
    for leftover in &left {
        if let (Some(file), Some(stacks)) = (leftover["file"].as_str(), leftover["stacks"].as_u64()) {
            gauges.set("ci.compiler.output", &skin, &format!("leftover:{file}"), stacks as f64);
        }
    }
    gauges.send();
    println!(
        "{}",
        json!({ "ok": true, "skin": skin, "bundle": at.display().to_string(), "runtimeXStack": out.runtime_xstack, "runtimeYStack": out.runtime_ystack,
            "hoistedStyles": out.hoisted_styles, "stableStyleViews": out.stable_style_views, "bundleBytes": out.bundle_bytes, "leftovers": left })
    );
    Some(0)
}
