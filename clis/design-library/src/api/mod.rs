//! The `wf design` verbs: argv in, one JSON line out. Each runs a use case its caller wired.
mod app;
mod capture;
mod fidelity;
pub mod help_table;
mod library;
mod pack;
mod publish;
mod refresh;
mod screen;
mod tokens;

use crate::application::ports::{Place, Sources};
use crate::application::draw_app::AppScreens;
use crate::application::judge_app::Judging;
use crate::application::{Design, Failure};
use serde_json::json;
use std::path::Path;
use use_case::blocking::UseCase;
use wf_kit::args::parse_spec;

/// The use cases over the canvas and the showcase one run of a verb names.
pub trait Wiring {
    fn design(&self, canvas: Place, showcase: Sources) -> UseCase<Design>;
    /// The use case over the screen list and the captures of its visits.
    fn app(&self, screens: &Path, visits: &Path) -> UseCase<AppScreens>;
    /// The same, with the models that judge the captures.
    fn judging(&self, screens: &Path, visits: &Path) -> UseCase<Judging>;
}

/// The canvas the repository's record names, or the one `--fingerprints` does.
fn recorded(p: &wf_kit::args::Parsed) -> Place {
    Place { record: p.val("fingerprints").map(str::to_string), ..Place::default() }
}

pub fn run(args: &[String], wired: &dyn Wiring) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    let (command, outcome, next) = match verb.as_str() {
        "script" => ("design script", library::script(&parse_spec(rest, &library::SPEC)?, wired), "wf design pack the scripts and run them from the upload, or run each in order through the Figma connector's use_figma"),
        "structure" => ("design structure", library::structure(&parse_spec(rest, &library::STRUCTURE_SPEC)?, wired), "run the script through use_figma and read `findings` in its answer; run it again after every wf design script run, which lays a redrawn set out as a strip"),
        "app" => ("design app", app::app(&parse_spec(rest, &app::SPEC)?, wired), "run open.js through use_figma; for the pages package and then each other: ask upload_assets for one address on the page it answered, POST package.svg there as image/svg+xml, run run.js; then close.js"),
        "twins" => ("design twins", app::twins(&parse_spec(rest, &app::SPEC)?, wired), "read `elements` in the report: a finding on many screens has one cause in the app"),
        "judge" => ("design judge", app::judge(&parse_spec(rest, &app::SPEC)?, wired), "read the agreed places in the record, likely defects first; wf design app --verdicts <the record> writes them under the frames"),
        "pack" => ("design pack", pack::pack(&parse_spec(rest, &pack::SPEC)?, wired), "run open.js through use_figma, ask the connector's upload_assets for one address on the page it answers, POST the package there with its type, run each run script in order, then close.js"),
        "coverage" => ("design coverage", library::coverage(&parse_spec(rest, &library::COVERAGE_SPEC)?, wired), "give a missing member a showcase item with declared states before a screen that uses it is drawn"),
        "stale" => ("design stale", library::stale(&parse_spec(rest, &library::STALE_SPEC)?, wired), "redraw the stale and new states in Figma (wf design script), then record them with --write"),
        "sheet" => ("design sheet", fidelity::sheet(&parse_spec(rest, &fidelity::SHEET_SPEC)?, wired), "run the script through use_figma and save its answer, screenshot the node it names as `sheet` at its full size, then wf design fidelity"),
        "fidelity" => ("design fidelity", fidelity::fidelity(&parse_spec(rest, &fidelity::FIDELITY_SPEC)?, wired), "look at a failed state's two crops (--out) before changing the builder"),
        "capture" => ("design capture", capture::capture(&parse_spec(rest, &capture::SPEC)?, wired), "wf design stale --layers <the directory> --skin <the skin> says which of them Figma is behind on"),
        "undeclared" => ("design undeclared", capture::undeclared(&parse_spec(rest, &capture::UNDECLARED_SPEC)?, wired), "declare each reported screen as a state of its showcase item (catalog.ts and the item), or leave it: nothing fails on this list"),
        "screen" => ("design screen", screen::screen(&parse_spec(rest, &screen::SCREEN_SPEC)?, wired), "run the script through use_figma and save its answer as it is, then wf design layout once per skin"),
        "layout" => ("design layout", screen::layout(&parse_spec(rest, &screen::LAYOUT_SPEC)?, wired), "a defect inside an instance is the library's: fix the capture or the builder and redraw; one between instances is the screen's"),
        "tokens" => ("design tokens", tokens::tokens(&parse_spec(rest, &tokens::SPEC)?, wired), "run the script through use_figma: once for the library page, once more with --page for each page of screens"),
        "publish" => ("design publish", publish::publish(&parse_spec(rest, &publish::SPEC)?, wired), "wf design refresh writes the script that brings a file that uses the library to this version"),
        "film" => ("design film", publish::film(&parse_spec(rest, &publish::FILM_SPEC)?, wired), "watch it; crop the editor's panels and account before it goes anywhere public"),
        "refresh" => ("design refresh", refresh::refresh(&parse_spec(rest, &refresh::SPEC)?, wired), "run the script through use_figma with the key of each file that uses the library; its `old` lists what is still behind"),
        "unpublished" => ("design unpublished", publish::unpublished(&parse_spec(rest, &publish::UNPUBLISHED_SPEC)?, wired), "wf design publish publishes them, on the Mac that holds the sign-in"),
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
