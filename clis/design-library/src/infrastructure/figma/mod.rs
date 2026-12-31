//! The Figma adapter of the canvas. Nothing here talks to Figma: a plan becomes a Plugin API script an agent runs through
//! the Figma connector's use_figma, and what the script answers comes back as a file the agent saved.
use crate::application::ports::{Canvas, Plan, Record};
use crate::application::{failed, Failure};
use crate::infrastructure::files;
use harness_core::golden::Image;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const BUILD: &str = include_str!("build.mts");
const SHEET: &str = include_str!("sheet.mts");
const SCREEN: &str = include_str!("screen.mts");
const TOKENS: &str = include_str!("tokens.mts");

/// Where the fingerprints of what Figma was last drawn from are kept, with the fidelity threshold beside them.
const FINGERPRINTS: &str = "frontend/libraries/skin/figma/fingerprints.json";

/// The Figma connector takes 50,000 characters of code a call; the rest is headroom.
const MAX_CHARS: usize = 45_000;

pub struct FigmaCanvas {
    record: PathBuf,
    /// Each script as Figma runs it, by its entry point: Node strips a script's types once a run.
    scripts: RefCell<HashMap<&'static str, String>>,
}

impl FigmaCanvas {
    /// `record` is the record's file when not the repository's own.
    pub fn new(record: Option<&str>) -> Self {
        let record = record.map(PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(FINGERPRINTS));
        FigmaCanvas { record, scripts: RefCell::default() }
    }
}

/// A script as the JavaScript Figma runs: types blanked out, then the blank lines and comments that leaves dropped.
fn runnable(source: &str) -> Result<String, Failure> {
    let js = harness_browser::driver::page_script(source).map_err(|e| failed(e, "put Node 22.13 or later on the PATH, or name it in WF_NODE"))?;
    Ok(js.lines().map(str::trim_end).filter(|line| !line.is_empty() && !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n"))
}

impl Canvas for FigmaCanvas {
    fn program(&self, plan: &Plan) -> Result<String, Failure> {
        let (source, entry, data) = match plan {
            Plan::Library(data) => (BUILD, "buildLibrary", data),
            Plan::Sheet(data) => (SHEET, "buildSheet", data),
            Plan::Screens(data) => (SCREEN, "readScreens", data),
            Plan::Tokens(data) => (TOKENS, "syncTokens", data),
        };
        let mut scripts = self.scripts.borrow_mut();
        if !scripts.contains_key(entry) {
            scripts.insert(entry, runnable(source)?);
        }
        Ok(format!("{}\nreturn await {entry}({data});\n", scripts[entry]))
    }

    fn longest(&self) -> usize {
        MAX_CHARS
    }

    fn hand_over(&self, program: &str, to: &Path, next: &'static str) -> Result<(), Failure> {
        files::write(to, program.as_bytes()).map_err(|e| failed(format!("cannot write {}: {e}", to.display()), next))
    }

    fn answer(&self, from: &Path, unread: &'static str, unlike: &'static str) -> Result<Value, Failure> {
        files::json(from, unread, unlike)
    }

    fn picture(&self, from: &Path, next: &'static str) -> Result<Image, Failure> {
        files::picture(from, next)
    }

    fn record(&self, next: &'static str) -> Result<Record, Failure> {
        let file = self.record.clone();
        let stored = match std::fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| failed(format!("{} is not JSON: {e}", file.display()), "restore the file from git"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({ "threshold": 0.01, "skins": {} }),
            Err(e) => return Err(failed(format!("cannot read {}: {e}", file.display()), next)),
        };
        Ok(Record { file, stored })
    }

    fn keep(&self, record: &Record, next: &'static str) -> Result<(), Failure> {
        let text = serde_json::to_string_pretty(&record.stored).map_err(|e| failed(e.to_string(), next))?;
        files::write(&record.file, (text + "\n").as_bytes()).map_err(|e| failed(format!("cannot write {}: {e}", record.file.display()), "give --fingerprints a file that can be written"))
    }
}
