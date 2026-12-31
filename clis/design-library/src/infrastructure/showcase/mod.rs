//! The web adapter of the showcase: its states are captured in a browser session, its files read from the repository.
pub(crate) mod capture;
mod crawl;
mod sources;

use crate::application::ports::{Showcase, Shown, Sources};
use crate::application::Failure;
use crate::domain::library::tree::State;
use crate::domain::screen::reach::Crawl;
use crate::domain::tokens::Tokens;
use crate::infrastructure::files;
use harness_core::golden::Image;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub struct WebShowcase {
    at: Sources,
}

impl WebShowcase {
    pub fn new(at: Sources) -> Self {
        WebShowcase { at }
    }
}

impl Showcase for WebShowcase {
    fn declared(&self) -> Result<Vec<(String, String)>, Failure> {
        Ok(capture::plan(&self.at)?.states)
    }

    fn titles(&self) -> Result<Vec<(String, String)>, Failure> {
        capture::titles(&self.at)
    }

    fn capture(&self, shown: &Shown, skin: &str, out: &Path) -> Result<(Vec<String>, u64), Failure> {
        capture::capture(&self.at, shown, skin, out)
    }

    fn capture_skins(&self, export: &str, skins: &[String], scheme: &str, keep: Option<&Path>) -> Result<Vec<Vec<State>>, Failure> {
        let out = keep.map_or_else(|| std::env::temp_dir().join(format!("wf-design-stale-{}", std::process::id())), |kept| kept.join(scheme));
        let captured = capture::capture_skins(&self.at, export, skins, scheme, &out).and_then(|()| skins.iter().map(|skin| sources::captured(&out.join(skin))).collect());
        if keep.is_none() {
            let _ = std::fs::remove_dir_all(&out);
        }
        captured
    }

    fn captured(&self, dir: &Path) -> Result<Vec<State>, Failure> {
        sources::captured(dir)
    }

    fn shot(&self, dir: &Path, name: &str) -> Option<Result<Image, Failure>> {
        let shot = dir.join(format!("{name}.png"));
        shot.is_file().then(|| files::picture(&shot, "take the screen shot again: wf browser take-screenshot"))
    }

    fn crawl(&self, export: &str, skin: &str, states: &[(String, String)], budget: &str, keep: Option<&Path>) -> Result<Vec<(Crawl, u64)>, Failure> {
        crawl::crawl(export, skin, states, budget, keep)
    }

    fn members(&self) -> Result<(Vec<String>, BTreeSet<String>), Failure> {
        sources::members(&self.at)
    }

    fn source_hash(&self, roots: &[String]) -> Result<(String, usize), Failure> {
        let repo = wf_kit::root::repo_root();
        sources::source_hash(&roots.iter().map(|root| repo.join(root)).collect::<Vec<PathBuf>>())
    }

    fn tokens(&self) -> Result<Tokens, Failure> {
        sources::tokens(&self.at)
    }

    fn revision(&self) -> Result<String, Failure> {
        sources::revision()
    }

    fn screen(&self, file: &Path) -> Result<Value, Failure> {
        let next = "capture the real screen in this skin with wf browser layers --id <the screen's test id> --out";
        files::json(file, next, next)
    }

    fn picture(&self, file: &Path, next: &'static str) -> Result<Image, Failure> {
        files::picture(file, next)
    }

    fn keep(&self, image: &Image, file: &Path) -> Result<(), Failure> {
        files::keep(image, file)
    }
}
