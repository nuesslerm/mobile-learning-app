//! A git hook runs the checkout's own build, never the `wf` on PATH (`wf check --hook-launcher`): that one is a release build that goes stale, so a
//! hook that calls it checks the tree against yesterday's rules. Every `wf` command word or `command -v wf` in a lefthook.yml job (or a script of
//! `.lefthook/`) is a finding; `${CARGO_TARGET_DIR:-clis/target}/debug/wf-lazy` is what it takes. A job that must use the installed `wf` is
//! recorded, with its reason, in the shrink-only `data/hook-launcher-known.json`. Read from the text with no toolchain, like `ts_packages`.
use crate::infrastructure::known::{self, find, Finding};
use serde_json::{json, Value as Json};
use std::path::Path;
use yaml_rust2::{Yaml, YamlLoader};

/// What configures the commit hooks.
pub const CONFIG: &str = "lefthook.yml";
pub const KNOWN: &str = "clis/pipeline/data/hook-launcher-known.json";
const LAUNCHER: &str = "${CARGO_TARGET_DIR:-clis/target}/debug/wf-lazy";

/// How many jobs run before a commit.
pub fn pre_commit_jobs(root: &Path) -> Option<usize> {
    let docs = YamlLoader::load_from_str(&std::fs::read_to_string(root.join(CONFIG)).ok()?).ok()?;
    let jobs = &docs.first()?["pre-commit"]["jobs"];
    Some(match jobs {
        Yaml::Array(a) => a.len(),
        _ => 0,
    })
}

pub struct Report {
    pub json: Json,
    pub findings: Vec<String>,
}

fn bare_wf(line: &str) -> bool {
    if line.contains("command -v wf") && !line.contains("command -v wf-") {
        return true;
    }
    let spaced = line.replace("&&", "\n").replace("||", "\n").replace(['|', ';', '(', '{', '`'], "\n");
    spaced.lines().any(|segment| {
        let mut words = segment.trim().trim_start_matches("run:").trim().trim_start_matches("- ").split_whitespace();
        words.find(|w| !w.contains('=') && !matches!(*w, ">-" | "|" | ">")) == Some("wf")
    })
}

fn scan(file: &str, text: &str, script: bool, out: &mut Vec<Finding>) {
    let mut job = file.to_string();
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(name) = trimmed.strip_prefix("- name:") {
            job = name.trim().to_string();
        }
        if trimmed.starts_with('#') || !bare_wf(line) {
            continue;
        }
        let key = format!("hook-launcher|{file}|{job}");
        if !out.iter().any(|f| f.key == key) {
            let place = if script { file.to_string() } else { format!("{file}: job {job}") };
            out.push(find(key, format!("{place} (line {}) runs the `wf` on PATH, a stale release build; use {LAUNCHER}", n + 1)));
        }
    }
}

fn walk_scripts(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_scripts(&path, out);
        } else if path.extension().is_some_and(|e| e == "sh") {
            out.push(path);
        }
    }
}

fn gather(root: &Path) -> Vec<Finding> {
    let mut found = Vec::new();
    if let Ok(text) = std::fs::read_to_string(root.join("lefthook.yml")) {
        scan("lefthook.yml", &text, false, &mut found);
    }
    let mut scripts = Vec::new();
    walk_scripts(&root.join(".lefthook"), &mut scripts);
    for file in scripts {
        if let (Ok(text), Ok(rel)) = (std::fs::read_to_string(&file), file.strip_prefix(root)) {
            scan(&rel.to_string_lossy(), &text, true, &mut found);
        }
    }
    found
}

pub fn write_known(root: &Path) -> usize {
    let note = "Hook jobs that run the `wf` on PATH on purpose, each with its reason. The file only shrinks: an entry that no longer occurs must be removed and an entry added since HEAD fails `wf check --hook-launcher`.";
    known::write(root, KNOWN, note, &gather(root))
}

pub fn check(root: &Path) -> Report {
    let found = gather(root);
    let (violations, rows, known_count, baseline) = known::apply(root, KNOWN, &found);
    let json = json!({ "findingsTotal": found.len(), "known": known_count, "baseline": baseline, "new": violations.len(), "findings": rows, "violations": violations });
    Report { json, findings: violations }
}

pub fn count(root: &Path) -> usize {
    check(root).findings.len()
}
