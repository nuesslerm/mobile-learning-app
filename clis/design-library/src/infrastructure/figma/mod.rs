//! The Figma adapter of the canvas. Drawing never talks to Figma: a plan becomes a Plugin API script an agent runs through
//! the Figma connector's use_figma, and what the script answers comes back as a file the agent saved. Publishing does,
//! through the editor (`publish`).
mod film;
mod publish;

use crate::application::ports::{Canvas, Package, Place, Plan, Record};
use crate::application::{failed, Failure};
use crate::domain::library::publish::Change;
use crate::domain::library::tree::Picture;
use crate::infrastructure::files;
use harness_core::golden::Image;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const LAYERS: &str = include_str!("layers.mts");
const BUILD: &str = include_str!("build.mts");
const SHEET: &str = include_str!("sheet.mts");
const SCREEN: &str = include_str!("screen.mts");
const TOKENS: &str = include_str!("tokens.mts");
const STRUCTURE: &str = include_str!("structure.mts");
const REFRESH: &str = include_str!("refresh.mts");
const APP_PAGES: &str = include_str!("app_pages.mts");
const APP_FRAMES: &str = include_str!("app_frames.mts");
const APP_JOURNEYS: &str = include_str!("app_journeys.mts");
const CARRY: &str = include_str!("carry.mts");

/// Where the fingerprints of what Figma was last drawn from are kept, with the fidelity threshold beside them.
const FINGERPRINTS: &str = "frontend/libraries/skin/figma/fingerprints.json";

/// The Figma connector takes 50,000 characters of code a call; the rest is headroom.
const MAX_CHARS: usize = 45_000;

/// The page an uploaded package lands on, and is read from.
const PACKAGE_PAGE: &str = ".transport";

pub struct FigmaCanvas {
    record: PathBuf,
    file: Option<String>,
    profile: String,
    recording: Option<PathBuf>,
    /// Each script as Figma runs it, by its entry point: Node strips a script's types once a run.
    scripts: RefCell<HashMap<&'static str, String>>,
}

impl FigmaCanvas {
    pub fn new(at: Place) -> Self {
        let record = at.record.map(PathBuf::from).unwrap_or_else(|| wf_kit::root::repo_root().join(FINGERPRINTS));
        FigmaCanvas { record, file: at.file, profile: at.profile.unwrap_or_else(|| publish::PROFILE.into()), recording: at.recording.map(PathBuf::from), scripts: RefCell::default() }
    }

    /// The library file's key: the one given, else the one the record names.
    fn file(&self) -> Result<String, Failure> {
        let next = "name the library file: --file <key>, or \"file\" in the record";
        let recorded = || self.record(next).map(|record| record.stored["file"].as_str().map(str::to_string));
        self.file.clone().map_or_else(recorded, |given| Ok(Some(given)))?.ok_or_else(|| failed(format!("{} names no library file", self.record.display()), next))
    }

    /// The script that calls `entry` of the last of `sources` with `data`; the ones before it hold what it imports.
    fn calling(&self, sources: &[&str], entry: &'static str, data: &Value) -> Result<String, Failure> {
        let mut scripts = self.scripts.borrow_mut();
        if !scripts.contains_key(entry) {
            scripts.insert(entry, runnable(&sources.join("\n"))?);
        }
        Ok(format!("{}\nreturn await {entry}({data});\n", scripts[entry]))
    }
}

/// A program as the text of an SVG text element: Figma imports it as a text layer, collapsing white space, so all but
/// plain printable characters are percent-encoded, which `decodeURIComponent` undoes on the canvas.
fn packed(program: &str) -> String {
    let mut out = String::with_capacity(program.len() * 2);
    for byte in program.bytes() {
        match byte {
            0x21..=0x7e if !b"%<>&".contains(&byte) => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// FNV-1a over the packed text, as the carry program computes it over what the canvas holds.
fn hashed(text: &str) -> String {
    format!("{:08x}", text.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)))
}

/// A script as the JavaScript Figma runs: types blanked out, then the blank lines and comments that leaves dropped, and
/// the imports, whose files stand before it.
fn runnable(source: &str) -> Result<String, Failure> {
    let js = harness_browser::driver::page_script(source).map_err(|e| failed(e, "put Node 22.13 or later on the PATH, or name it in WF_NODE"))?;
    Ok(js.lines().map(str::trim_end).filter(|line| !line.is_empty() && !line.trim_start().starts_with("//") && !line.starts_with("import ")).collect::<Vec<_>>().join("\n"))
}

impl Canvas for FigmaCanvas {
    fn program(&self, plan: &Plan) -> Result<String, Failure> {
        let (sources, entry, data): (&[&str], _, _) = match plan {
            Plan::Library(data) => (&[LAYERS, BUILD], "buildLibrary", data),
            Plan::Sheet(data) => (&[SHEET], "buildSheet", data),
            Plan::Screens(data) => (&[SCREEN], "readScreens", data),
            Plan::Tokens(data) => (&[TOKENS], "syncTokens", data),
            Plan::Structure(data) => (&[STRUCTURE], "structureLibrary", data),
            Plan::Refresh(data) => (&[REFRESH], "refreshInstances", data),
            Plan::AppPages(data) => (&[APP_PAGES], "layOutApp", data),
            Plan::AppFrames(data) => (&[LAYERS, APP_FRAMES], "drawFrames", data),
            Plan::AppJourneys(data) => (&[APP_PAGES, APP_JOURNEYS], "drawJourneys", data),
        };
        self.calling(sources, entry, data)
    }

    fn longest(&self) -> usize {
        MAX_CHARS
    }

    fn hand_over(&self, program: &str, to: &Path, next: &'static str) -> Result<(), Failure> {
        files::write(to, program.as_bytes()).map_err(|e| failed(format!("cannot write {}: {e}", to.display()), next))
    }

    fn handed(&self, from: &Path, next: &'static str) -> Result<String, Failure> {
        std::fs::read_to_string(from).map_err(|e| failed(format!("cannot read {}: {e}", from.display()), next))
    }

    fn pack(&self, programs: &[(String, String)], pictures: &[Picture]) -> Result<Package, Failure> {
        let step = |data: Value| self.calling(&[CARRY], "carryPrograms", &data);
        let mut layers = String::new();
        let (mut runs, mut all) = (Vec::new(), Vec::new());
        for (name, program) in programs {
            let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' }).collect();
            let text = packed(program);
            let one = json!({ "name": name, "hash": hashed(&text) });
            runs.push(step(json!({ "step": "run", "page": PACKAGE_PAGE, "programs": [one] }))?);
            all.push(one);
            layers.push_str(&format!("<text id=\"{name}\" x=\"0\" y=\"5\" font-family=\"Inter\" font-size=\"1\">{text}</text>\n"));
        }
        // The canvas makes each a rectangle of this name filled with the picture, which stays in the file once a layer shows it.
        for Picture { name, png } in pictures {
            layers.push_str(&format!("<image id=\"{name}\" x=\"0\" y=\"0\" width=\"10\" height=\"10\" href=\"data:image/png;base64,{png}\"/>\n"));
        }
        Ok(Package {
            upload: format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\" viewBox=\"0 0 10 10\">\n{layers}</svg>\n"),
            file: "package.svg",
            kind: "image/svg+xml",
            open: step(json!({ "step": "open", "page": PACKAGE_PAGE }))?,
            runs,
            all: step(json!({ "step": "run", "page": PACKAGE_PAGE, "programs": all }))?,
            close: step(json!({ "step": "close", "page": PACKAGE_PAGE }))?,
        })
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

    fn unpublished(&self) -> Result<Vec<Change>, Failure> {
        let file = self.file()?;
        publish::unpublished(&publish::Container::found(&self.profile, None), &file)
    }

    fn publish(&self, describe: &dyn Fn(&[Change]) -> String) -> Result<(Vec<Change>, Option<String>), Failure> {
        let file = self.file()?;
        publish::publish(&publish::Container::found(&self.profile, self.recording.clone()), &file, describe)
    }

    fn film(&self, nodes: &[String]) -> Result<(), Failure> {
        let file = self.file()?;
        publish::film(&publish::Container::found(&self.profile, self.recording.clone()), &file, nodes)
    }

    fn sign_in(&self) -> Result<String, Failure> {
        publish::sign_in(&publish::Container::found(&self.profile, None))
    }
}
