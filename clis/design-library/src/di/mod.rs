//! The composition root: the Figma canvas, the web showcase the files of visits and the
//! vision models behind the verbs, and the command the router mounts.
use crate::api::{self, Wiring};
use crate::application::ports::{Place, Sources};
use crate::application::draw_app::AppScreens;
use crate::application::judge_app::Judging;
use crate::application::Design;
use crate::infrastructure::figma::FigmaCanvas;
use crate::infrastructure::judges::LadderJudges;
use crate::infrastructure::showcase::WebShowcase;
use crate::infrastructure::visits::VisitFiles;
use std::path::Path;
use std::rc::Rc;
use use_case::blocking::UseCase;

pub(crate) struct Wired;

impl Wiring for Wired {
    fn design(&self, canvas: Place, showcase: Sources) -> UseCase<Design> {
        UseCase::bind(Design { canvas: Rc::new(FigmaCanvas::new(canvas)), showcase: Rc::new(WebShowcase::new(showcase)) })
    }

    fn app(&self, screens: &Path, visits: &Path) -> UseCase<AppScreens> {
        UseCase::bind(AppScreens { canvas: Rc::new(FigmaCanvas::new(Place::default())), visits: Rc::new(VisitFiles::new(screens.into(), visits.into())) })
    }

    fn judging(&self, screens: &Path, visits: &Path) -> UseCase<Judging> {
        let wf = std::env::current_exe().unwrap_or_else(|_| "wf".into());
        UseCase::bind(Judging { visits: Rc::new(VisitFiles::new(screens.into(), visits.into())), judges: Box::new(LadderJudges::new(wf)) })
    }
}

fn run(args: &[String]) -> Option<i32> {
    api::run(args, &Wired)
}

pub const COMMANDS: &[(&str, wf_kit::cli::Handler)] = &[("design", run)];
