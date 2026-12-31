//! The composition root: the Figma canvas and the web showcase behind the verbs, and the command the router mounts.
use crate::api::{self, Wiring};
use crate::application::ports::{Place, Sources};
use crate::application::Design;
use crate::infrastructure::figma::FigmaCanvas;
use crate::infrastructure::showcase::WebShowcase;
use std::rc::Rc;
use use_case::blocking::UseCase;

pub(crate) struct Wired;

impl Wiring for Wired {
    fn design(&self, canvas: Place, showcase: Sources) -> UseCase<Design> {
        UseCase::bind(Design { canvas: Rc::new(FigmaCanvas::new(canvas)), showcase: Rc::new(WebShowcase::new(showcase)) })
    }
}

fn run(args: &[String]) -> Option<i32> {
    api::run(args, &Wired)
}

pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("design", run)];
