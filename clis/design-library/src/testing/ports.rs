//! The two ports held in memory, so a use case is tested with no Figma, no browser and no file.
use crate::application::ports::{Canvas, Package, Plan, Record, Showcase, Shown};
use crate::application::{failed, Failure};
use crate::domain::library::tree::State;
use crate::domain::screen::reach::Crawl;
use crate::domain::tokens::Tokens;
use harness_core::golden::Image;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const NOT_GIVEN: &str = "give the double what the test needs";

/// A canvas whose programs are the plans themselves, and whose record lives in `stored`.
pub(crate) struct MemoryCanvas {
    pub(crate) stored: RefCell<Value>,
    /// Every program handed over, with where it was to go.
    pub(crate) handed: RefCell<Vec<(PathBuf, String)>>,
}

impl MemoryCanvas {
    pub(crate) fn recorded(stored: Value) -> Self {
        MemoryCanvas { stored: RefCell::new(stored), handed: RefCell::default() }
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

    fn pack(&self, programs: &[(String, String)]) -> Result<Package, Failure> {
        let step = |step: &str, name: &str| json!({ "step": step, "name": name }).to_string();
        Ok(Package {
            upload: json!(programs).to_string(),
            file: "package.json",
            kind: "application/json",
            open: step("open", ""),
            runs: programs.iter().map(|(name, _)| step("run", name)).collect(),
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
}

/// A showcase of the captures it is given: `(item, state, the capture's root layer)` under every directory asked.
#[derive(Default)]
pub(crate) struct GivenShowcase {
    pub(crate) captures: Vec<(&'static str, &'static str, Value)>,
    /// The token source's text.
    pub(crate) tokens: &'static str,
}

impl Showcase for GivenShowcase {
    fn declared(&self) -> Result<Vec<(String, String)>, Failure> {
        Ok(self.captures.iter().map(|(item, state, _)| (item.to_string(), state.to_string())).collect())
    }

    fn capture(&self, _shown: &Shown, _skin: &str, _out: &Path) -> Result<(Vec<String>, u64), Failure> {
        Ok((self.captures.iter().map(|(item, state, _)| format!("{item}.{state}")).collect(), 0))
    }

    fn capture_skins(&self, _export: &str, skins: &[String], _keep: Option<&Path>) -> Result<Vec<Vec<State>>, Failure> {
        skins.iter().map(|_| self.captured(Path::new(""))).collect()
    }

    fn captured(&self, _dir: &Path) -> Result<Vec<State>, Failure> {
        let screen = json!({ "width": 418, "height": 916, "dpr": 3 });
        Ok(self.captures.iter().map(|(item, state, root)| State { item: item.to_string(), state: state.to_string(), capture: json!({ "screen": screen, "root": root }) }).collect())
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
