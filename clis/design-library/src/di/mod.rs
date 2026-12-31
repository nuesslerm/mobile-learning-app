//! The composition root: the Figma canvas and the web showcase behind the verbs, and the command the router mounts.
use crate::api::{self, Wiring};
use crate::application::ports::{Canvas, Place, Showcase, Sources};
use crate::infrastructure::figma::FigmaCanvas;
use crate::infrastructure::showcase::WebShowcase;

pub(crate) struct Wired;

impl Wiring for Wired {
    fn canvas(&self, at: Place) -> Box<dyn Canvas> {
        Box::new(FigmaCanvas::new(at))
    }

    fn showcase(&self, at: Sources) -> Box<dyn Showcase> {
        Box::new(WebShowcase::new(at))
    }
}

fn run(args: &[String]) -> Option<i32> {
    api::run(args, &Wired)
}

pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("design", run)];
