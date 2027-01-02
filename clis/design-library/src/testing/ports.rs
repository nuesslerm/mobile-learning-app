//! The ports held in memory, so a use case is tested with no Figma, no browser and no file.
use crate::application::ports::{Canvas, Judge, Judges, Package, Plan, Question, Record, Showcase, Shown, Visits};
use crate::application::{failed, Design, Failure};
use crate::domain::app::journeys::Link;
use crate::domain::app::pages::{Cell, Listed, Platform, Visit};
use crate::domain::library::publish::Change;
use crate::domain::library::tree::{Picture, State};
use crate::domain::screen::reach::Crawl;
use crate::domain::tokens::Tokens;
use harness_core::golden::Image;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use use_case::blocking::UseCase;

const NOT_GIVEN: &str = "give the double what the test needs";

/// The use cases over the two doubles.
pub(crate) fn design(canvas: &Rc<MemoryCanvas>, showcase: &GivenShowcase) -> UseCase<Design> {
    UseCase::bind(Design { canvas: canvas.clone(), showcase: Rc::new(showcase.clone()) })
}

/// A canvas whose programs are the plans themselves, and whose record lives in `stored`.
pub(crate) struct MemoryCanvas {
    pub(crate) stored: RefCell<Value>,
    /// Every program handed over, with where it was to go.
    pub(crate) handed: RefCell<Vec<(PathBuf, String)>>,
    pub(crate) unpublished: RefCell<Vec<Change>>,
    /// The description of each publish, oldest first.
    pub(crate) history: RefCell<Vec<String>>,
}

impl MemoryCanvas {
    pub(crate) fn recorded(stored: Value) -> Rc<Self> {
        Rc::new(MemoryCanvas { stored: RefCell::new(stored), handed: RefCell::default(), unpublished: RefCell::default(), history: RefCell::default() })
    }
}

impl Canvas for MemoryCanvas {
    fn program(&self, plan: &Plan) -> Result<String, Failure> {
        let (kind, data) = match plan {
            Plan::Library(data) => ("library", data),
            Plan::Sheet(data) => ("sheet", data),
            Plan::Screens(data) => ("screens", data),
            Plan::Tokens(data) => ("tokens", data),
            Plan::Structure(data) => ("structure", data),
            Plan::Refresh(data) => ("refresh", data),
            Plan::AppPages(data) => ("app pages", data),
            Plan::AppFrames(data) => ("app frames", data),
            Plan::AppJourneys(data) => ("app journeys", data),
        };
        Ok(json!({ "plan": kind, "data": data }).to_string())
    }

    fn longest(&self) -> usize {
        45_000
    }

    fn hand_over(&self, program: &str, to: &Path, _next: &'static str) -> Result<(), Failure> {
        self.handed.borrow_mut().push((to.to_path_buf(), program.to_string()));
        Ok(())
    }

    fn handed(&self, from: &Path, next: &'static str) -> Result<String, Failure> {
        self.handed.borrow().iter().rev().find(|(to, _)| to == from).map(|(_, program)| program.clone()).ok_or_else(|| failed(format!("nothing at {}", from.display()), next))
    }

    fn pack(&self, programs: &[(String, String)], pictures: &[Picture]) -> Result<Package, Failure> {
        let step = |step: &str, name: &str| json!({ "step": step, "name": name }).to_string();
        Ok(Package {
            upload: json!({ "programs": programs, "pictures": pictures.iter().map(|one| &one.name).collect::<Vec<_>>() }).to_string(),
            file: "package.json",
            kind: "application/json",
            open: step("open", ""),
            runs: programs.iter().map(|(name, _)| step("run", name)).collect(),
            all: step("all", ""),
            close: step("close", ""),
        })
    }

    fn answer(&self, from: &Path, unread: &'static str, _unlike: &'static str) -> Result<Value, Failure> {
        Err(failed(format!("no answer at {}", from.display()), unread))
    }

    fn picture(&self, from: &Path, next: &'static str) -> Result<Image, Failure> {
        Err(failed(format!("no picture at {}", from.display()), next))
    }

    fn record(&self, _next: &'static str) -> Result<Record, Failure> {
        Ok(Record { file: PathBuf::from("memory"), stored: self.stored.borrow().clone() })
    }

    fn keep(&self, record: &Record, _next: &'static str) -> Result<(), Failure> {
        *self.stored.borrow_mut() = record.stored.clone();
        Ok(())
    }

    fn unpublished(&self) -> Result<Vec<Change>, Failure> {
        Ok(self.unpublished.borrow().clone())
    }

    fn publish(&self, describe: &dyn Fn(&[Change]) -> String) -> Result<(Vec<Change>, Option<String>), Failure> {
        let changes = self.unpublished.take();
        if changes.is_empty() {
            return Ok((changes, None));
        }
        self.history.borrow_mut().push(describe(&changes));
        Ok((changes, self.history.borrow().last().cloned()))
    }

    fn film(&self, _: &[String]) -> Result<(), Failure> {
        Ok(())
    }

    fn sign_in(&self) -> Result<String, Failure> {
        Ok("memory".into())
    }
}

/// A showcase of the captures it is given: `(item, state, the capture's root layer)` under every directory asked.
#[derive(Clone, Default)]
pub(crate) struct GivenShowcase {
    pub(crate) captures: Vec<(&'static str, &'static str, Value)>,
    /// The same in the light appearance, where a test tells the two apart.
    pub(crate) light: Vec<(&'static str, &'static str, Value)>,
    /// The token source's text.
    pub(crate) tokens: &'static str,
    pub(crate) revision: &'static str,
}

fn states(captures: &[(&'static str, &'static str, Value)]) -> Vec<State> {
    let screen = json!({ "width": 418, "height": 916, "dpr": 3 });
    captures.iter().map(|(item, state, root)| State { item: item.to_string(), state: state.to_string(), capture: json!({ "screen": screen, "root": root }) }).collect()
}

impl Showcase for GivenShowcase {
    fn declared(&self) -> Result<Vec<(String, String)>, Failure> {
        Ok(self.captures.iter().map(|(item, state, _)| (item.to_string(), state.to_string())).collect())
    }

    fn titles(&self) -> Result<Vec<(String, String)>, Failure> {
        Ok(Vec::new())
    }

    fn capture(&self, _shown: &Shown, _skin: &str, _out: &Path) -> Result<(Vec<String>, u64), Failure> {
        Ok((self.captures.iter().map(|(item, state, _)| format!("{item}.{state}")).collect(), 0))
    }

    fn capture_skins(&self, _export: &str, skins: &[String], scheme: &str, _keep: Option<&Path>) -> Result<Vec<Vec<State>>, Failure> {
        let shown = if scheme == "light" && !self.light.is_empty() { &self.light } else { &self.captures };
        Ok(skins.iter().map(|_| states(shown)).collect())
    }

    fn captured(&self, _dir: &Path) -> Result<Vec<State>, Failure> {
        Ok(states(&self.captures))
    }

    fn shot(&self, _dir: &Path, _name: &str) -> Option<Result<Image, Failure>> {
        None
    }

    fn crawl(&self, _export: &str, _skin: &str, _states: &[(String, String)], _budget: &str, _keep: Option<&Path>) -> Result<Vec<(Crawl, u64)>, Failure> {
        Ok(Vec::new())
    }

    fn members(&self) -> Result<(Vec<String>, BTreeSet<String>), Failure> {
        Ok((Vec::new(), BTreeSet::new()))
    }

    fn source_hash(&self, _roots: &[String]) -> Result<(String, usize), Failure> {
        Err(failed("no sources", NOT_GIVEN))
    }

    fn tokens(&self) -> Result<Tokens, Failure> {
        Tokens::read(self.tokens).map_err(|e| failed(e, NOT_GIVEN))
    }

    fn revision(&self) -> Result<String, Failure> {
        Ok(self.revision.to_string())
    }

    fn screen(&self, file: &Path) -> Result<Value, Failure> {
        Err(failed(format!("no screen at {}", file.display()), NOT_GIVEN))
    }

    fn picture(&self, file: &Path, next: &'static str) -> Result<Image, Failure> {
        Err(failed(format!("no picture at {}", file.display()), next))
    }

    fn keep(&self, _image: &Image, _file: &Path) -> Result<(), Failure> {
        Ok(())
    }
}

/// Visits that captured every screen named, in every skin given, on both platforms; a screenshot is `shot` bytes.
#[derive(Default)]
pub(crate) struct GivenVisits {
    /// `(id, route, state)`.
    pub(crate) screens: Vec<(&'static str, &'static str, &'static str)>,
    pub(crate) skins: Vec<&'static str>,
    pub(crate) shot: usize,
}

impl Visits for GivenVisits {
    fn listed(&self) -> Result<Vec<Listed>, Failure> {
        Ok(self.screens.iter().map(|(id, route, state)| Listed { id: id.to_string(), name: format!("{route} · {state}"), route: route.to_string() }).collect())
    }

    fn links(&self) -> Result<Vec<Link>, Failure> {
        Ok(Vec::new())
    }

    fn visits(&self) -> Result<Vec<Visit>, Failure> {
        let one = |platform: Platform, skin: &str| Visit { platform, skin: skin.to_string(), missed: self.screens.iter().map(|(id, ..)| (id.to_string(), None)).collect() };
        Ok(Platform::ALL.into_iter().flat_map(|platform| self.skins.iter().map(move |skin| one(platform, skin))).collect())
    }

    fn elements(&self, _cell: &Cell) -> Result<Value, Failure> {
        Ok(json!([{ "type": "XCUIElementTypeApplication", "visible": true, "frame": { "x": 0, "y": 0, "width": 402, "height": 874 } }]))
    }

    fn layers(&self, _cell: &Cell) -> Result<Value, Failure> {
        Ok(json!({ "screen": { "width": 402, "height": 874, "dpr": 3 }, "root": { "type": "frame", "name": "screen", "x": 0, "y": 0, "width": 402, "height": 874 } }))
    }

    fn shot(&self, _cell: &Cell) -> Result<String, Failure> {
        Ok("A".repeat(self.shot))
    }

    fn verdicts(&self, _file: &Path) -> Result<Vec<Value>, Failure> {
        Err(failed("no verdicts", NOT_GIVEN))
    }
}

/// Models that answer as `answers` says for their name, and a record in memory; clones share both.
#[derive(Clone)]
pub(crate) struct GivenJudges {
    offered: Vec<Judge>,
    answers: fn(&str) -> Option<String>,
    /// Every model asked, in order.
    pub(crate) asked: Arc<Mutex<Vec<String>>>,
    pub(crate) record: Arc<Mutex<Option<Value>>>,
}

impl GivenJudges {
    pub(crate) fn new(offered: Vec<Judge>, answers: fn(&str) -> Option<String>) -> Self {
        GivenJudges { offered, answers, asked: Arc::default(), record: Arc::default() }
    }
}

impl Judges for GivenJudges {
    fn offered(&self) -> Result<Vec<Judge>, Failure> {
        Ok(self.offered.clone())
    }

    fn ask(&self, judge: &Judge, _question: &Question) -> Result<String, String> {
        self.asked.lock().unwrap().push(judge.model.clone());
        (self.answers)(&judge.model).ok_or_else(|| "no answer".into())
    }

    fn recorded(&self, _file: &Path) -> Result<Option<Value>, Failure> {
        Ok(self.record.lock().unwrap().clone())
    }

    fn record(&self, _file: &Path, verdicts: &Value) -> Result<(), Failure> {
        *self.record.lock().unwrap() = Some(verdicts.clone());
        Ok(())
    }
}
