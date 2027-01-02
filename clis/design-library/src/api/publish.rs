//! `wf design publish` and `wf design unpublished`: the library file published from the canvas under a description
//! that names the commit, and what is still unpublished.
use super::Wiring;
use crate::application::ports::{Place, Sources};
use crate::application::publish::{FilmNodes, ListUnpublished, PublishLibrary, SignIn};
use crate::application::Failure;
use serde_json::{json, Value};
use wf_kit::args::{Parsed, Positional, Spec};

pub(super) const SPEC: Spec = Spec { values: &["file", "profile", "fingerprints", "record"], flags: &["sign-in"], positional: Positional::None, ..Spec::NONE };
pub(super) const UNPUBLISHED_SPEC: Spec = Spec { values: &["file", "profile", "fingerprints"], positional: Positional::None, ..Spec::NONE };

pub(super) const FILM_SPEC: Spec = Spec { values: &["file", "profile", "fingerprints", "record", "nodes"], positional: Positional::None, ..Spec::NONE };

fn place(p: &Parsed) -> Place {
    let given = |name: &str| p.val(name).map(str::to_string);
    Place { record: given("fingerprints"), file: given("file"), profile: given("profile"), recording: given("record") }
}

pub(super) fn publish(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let mut design = wired.design(place(p), Sources::default());
    if p.flag("sign-in") {
        return design.run(SignIn);
    }
    let mut published = design.run(PublishLibrary)?;
    if let Some(video) = p.val("record") {
        published["recording"] = json!(std::path::Path::new(video).exists().then_some(video));
    }
    Ok(published)
}

pub(super) fn unpublished(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    wired.design(place(p), Sources::default()).run(ListUnpublished)
}

pub(super) fn film(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let (Some(video), Some(nodes)) = (p.val("record"), p.val("nodes")) else {
        return Err(Failure { error: "film needs the nodes and where to record them".into(), next: "wf design film --nodes <id>,<id> --record <file.mp4>" });
    };
    let mut filmed = wired.design(place(p), Sources::default()).run(FilmNodes(nodes.split(',').map(str::to_string).collect()))?;
    filmed["recording"] = json!(std::path::Path::new(video).exists().then_some(video));
    filmed["pass"] = json!(!filmed["recording"].is_null());
    Ok(filmed)
}
