//! `wf design publish` and `wf design unpublished`: the library file published from the canvas under a description
//! that names the commit, and what is still unpublished.
use super::Wiring;
use crate::application::ports::{Place, Sources};
use crate::application::{publish as publishing, Failure};
use serde_json::Value;
use wf_kit::args::{Parsed, Positional, Spec};

pub(super) const SPEC: Spec = Spec { values: &["file", "profile", "fingerprints"], flags: &["sign-in"], positional: Positional::None, ..Spec::NONE };
pub(super) const UNPUBLISHED_SPEC: Spec = Spec { values: &["file", "profile", "fingerprints"], positional: Positional::None, ..Spec::NONE };

fn place(p: &Parsed) -> Place {
    let given = |name: &str| p.val(name).map(str::to_string);
    Place { record: given("fingerprints"), file: given("file"), profile: given("profile") }
}

pub(super) fn publish(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    let canvas = wired.canvas(place(p));
    if p.flag("sign-in") {
        return publishing::sign_in(&*canvas);
    }
    publishing::publish(&*canvas, &*wired.showcase(Sources::default()))
}

pub(super) fn unpublished(p: &Parsed, wired: &dyn Wiring) -> Result<Value, Failure> {
    publishing::unpublished(&*wired.canvas(place(p)))
}
