use crate::application::Failure;
use crate::domain::library::tree::State;
use crate::domain::screen::reach::Crawl;
use crate::domain::tokens::Tokens;
use harness_core::golden::Image;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// Where a capture finds the showcase: an address someone serves, or a web export this run serves itself.
pub enum Shown<'a> {
    Url(&'a str),
    Export(&'a str),
}

/// Where the showcase's parts are when not in the repository's own places, and how a capture of it runs.
#[derive(Default)]
pub struct Sources {
    pub catalog: Option<String>,
    pub contract: Option<String>,
    pub items: Option<String>,
    pub tokens: Option<String>,
    pub device: Option<String>,
    /// How long a state may take to show, in milliseconds.
    pub shown_ms: Option<u64>,
    /// `light` or `dark`; without it a state shows in the appearance the app prefers.
    pub scheme: Option<String>,
}

/// The skin showcase: the states it declares, what each looks like in a skin, and the sources it is rendered from.
pub trait Showcase {
    /// Every declared state as `(item, state)`, in the catalog's order.
    fn declared(&self) -> Result<Vec<(String, String)>, Failure>;
    /// `(item, title)` of every item that declares states: a title that is a member's name stands for that member.
    fn titles(&self) -> Result<Vec<(String, String)>, Failure>;
    /// One skin's declared states captured into `out`: their names, and their layers added up.
    fn capture(&self, shown: &Shown, skin: &str, out: &Path) -> Result<(Vec<String>, u64), Failure>;
    /// Each skin's states captured from an export in a session of its own, in the order of `skins`; kept under `keep`.
    fn capture_skins(&self, export: &str, skins: &[String], scheme: &str, keep: Option<&Path>) -> Result<Vec<Vec<State>>, Failure>;
    /// The states a capture left in `dir`.
    fn captured(&self, dir: &Path) -> Result<Vec<State>, Failure>;
    /// The screen shot a capture took of one state, when it took one.
    fn shot(&self, dir: &Path, name: &str) -> Option<Result<Image, Failure>>;
    /// Each state crawled from its own page, with how many controls the crawl did not get to try.
    fn crawl(&self, export: &str, skin: &str, states: &[(String, String)], budget: &str, keep: Option<&Path>) -> Result<Vec<(Crawl, u64)>, Failure>;
    /// The members of the skin contract, and those a showcase item shows.
    fn members(&self) -> Result<(Vec<String>, BTreeSet<String>), Failure>;
    /// One hash over the sources under the repository's `roots`, and how many files that is.
    fn source_hash(&self, roots: &[String]) -> Result<(String, usize), Failure>;
    fn tokens(&self) -> Result<Tokens, Failure>;
    /// The commit the sources are at.
    fn revision(&self) -> Result<String, Failure>;
    /// The capture of a real screen of the app.
    fn screen(&self, file: &Path) -> Result<Value, Failure>;
    fn picture(&self, file: &Path, next: &'static str) -> Result<Image, Failure>;
    fn keep(&self, image: &Image, file: &Path) -> Result<(), Failure>;
}
