//! `wf design capture` and `wf design undeclared`: one skin's declared states captured from the showcase, and the
//! screens a crawl of each state reaches that no state declares.
use super::Wiring;
use crate::application::capture::CaptureStates;
use crate::application::coverage::FindUndeclared;
use crate::application::ports::{Place, Shown, Sources};
use crate::application::{failed, Failure};
use serde_json::Value;
use std::path::Path;
use wf_kit::args::{Parsed, Positional, Spec};

const USAGE: &str = "wf design capture (--export <dir> | --url <showcase url>) --skin <id> --out <dir> [--scheme light|dark] [--device <name>]";
const UNDECLARED: &str = "wf design undeclared --export <dir> --skin <id> [--item <id>] [--max-actions <n>] [--out <dir>]";
/// How many controls a crawl of one state tries.
const MAX_ACTIONS: &str = "12";
pub(super) const SPEC: Spec = Spec { values: &["url", "export", "skin", "out", "scheme", "device", "catalog", "timeout"], positional: Positional::None, ..Spec::NONE };
pub(super) const UNDECLARED_SPEC: Spec = Spec { values: &["export", "skin", "item", "max-actions", "out", "catalog"], positional: Positional::None, ..Spec::NONE };

/// Where a capture finds the showcase and how it runs, as the arguments say.
pub(super) fn sources(p: &Parsed) -> Result<Sources, Failure> {
    let shown_ms = match p.val("timeout").map(str::parse::<u64>) {
        None => None,
        Some(Ok(ms)) => Some(ms),
        Some(Err(_)) => return Err(failed("--timeout wants milliseconds", USAGE)),
    };
    let scheme = match p.val("scheme") {
        None | Some("light" | "dark") => p.val("scheme").map(str::to_string),
        Some(_) => return Err(failed("--scheme wants light or dark", USAGE)),
    };
    Ok(Sources { catalog: p.val("catalog").map(str::to_string), device: p.val("device").map(str::to_string), shown_ms, scheme, ..Sources::default() })
}

pub(super) fn capture(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(skin), Some(out)) = (p.val("skin"), p.val("out")) else {
        return Err(failed("want --skin <id> and --out <dir>", USAGE));
    };
    let shown = match (p.val("url"), p.val("export")) {
        (Some(url), None) => Shown::Url(url),
        (None, Some(dir)) => Shown::Export(dir),
        _ => return Err(failed("want one of --export <dir> and --url <showcase url>", USAGE)),
    };
    wired.design(Place::default(), sources(p)?).run(CaptureStates { shown, skin, out: Path::new(out) })
}

pub(super) fn undeclared(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(export), Some(skin)) = (p.val("export"), p.val("skin")) else {
        return Err(failed("want --export <dir> and --skin <id>", UNDECLARED));
    };
    let budget = p.val("max-actions").unwrap_or(MAX_ACTIONS);
    wired.design(Place::default(), sources(p)?).run(FindUndeclared { export, skin, item: p.val("item"), budget, keep: p.val("out").map(Path::new) })
}
