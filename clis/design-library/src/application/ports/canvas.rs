use crate::application::Failure;
use crate::domain::library::publish::Change;
use crate::domain::library::tree::Picture;
use harness_core::golden::Image;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What a canvas is asked for, each with the data its program reads.
pub enum Plan<'a> {
    /// Component sets drawn from one batch of captured states.
    Library(&'a Value),
    /// One skin's drawn states laid out for a single picture.
    Sheet(&'a Value),
    /// The screens of a page, read back.
    Screens(&'a Value),
    /// The app's spacing, radii and font sizes as variables, a page's equal values bound to them.
    Tokens(&'a Value),
    /// The library file's pages laid out as planned and read back, or only read back.
    Structure(&'a Value),
    /// A file's instances of library components brought to their published version, or only checked against it.
    Refresh(&'a Value),
    /// Two pages of the app's screens, a platform each, laid out as planned and read back.
    AppPages(&'a Value),
    /// The cells of such a page drawn from what a visit captured.
    AppFrames(&'a Value),
    /// A page of the ways through an area of the app, its frames copied from the area's own page.
    AppJourneys(&'a Value),
}

/// Programs packed as one file the canvas takes as an upload, with the short programs that run them from there: `open`
/// makes the place the upload goes to, a run each program in its order, `all` every one of them in one go, `close` takes the place away again.
pub struct Package {
    pub upload: String,
    /// The upload's file name and its media type.
    pub file: &'static str,
    pub kind: &'static str,
    pub open: String,
    pub runs: Vec<String>,
    pub all: String,
    pub close: String,
}

/// Which canvas, when not the one the repository's record names.
#[derive(Default)]
pub struct Place {
    /// The file of what the canvas was last drawn from.
    pub record: Option<String>,
    /// The canvas's own name for the library file.
    pub file: Option<String>,
    /// The saved sign-in a publish runs under.
    pub profile: Option<String>,
    /// The video a publish is recorded to.
    pub recording: Option<String>,
}

/// What the canvas was last drawn from, and the file that says so.
pub struct Record {
    pub file: PathBuf,
    pub stored: Value,
}

/// Where the library is drawn. Only an agent reaches the canvas, so a plan leaves as a program for the agent to run and an
/// answer comes back as a file the agent saved.
pub trait Canvas {
    /// The program that carries `plan` out when the canvas runs it.
    fn program(&self, plan: &Plan) -> Result<String, Failure>;
    /// The longest program the canvas takes in one run.
    fn longest(&self) -> usize;
    fn hand_over(&self, program: &str, to: &Path, next: &'static str) -> Result<(), Failure>;
    /// A program handed over earlier, read back.
    fn handed(&self, from: &Path, next: &'static str) -> Result<String, Failure>;
    /// `(name, program)` each, packed with the pictures they draw: an agent uploads a file where it would otherwise have to write every program out.
    fn pack(&self, programs: &[(String, String)], pictures: &[Picture]) -> Result<Package, Failure>;
    /// What a program answered: `unread` is what to do when the file is missing, `unlike` when it is not an answer.
    fn answer(&self, from: &Path, unread: &'static str, unlike: &'static str) -> Result<Value, Failure>;
    fn picture(&self, from: &Path, next: &'static str) -> Result<Image, Failure>;
    /// The record, or an empty one at the default threshold when the canvas was never drawn.
    fn record(&self, next: &'static str) -> Result<Record, Failure>;
    fn keep(&self, record: &Record, next: &'static str) -> Result<(), Failure>;
    /// What the canvas holds that its published library does not.
    fn unpublished(&self) -> Result<Vec<Change>, Failure>;
    /// Publishes every unpublished change under the words `describe` gives them, and answers them with the entry the
    /// canvas's history holds for the publish. Nothing unpublished publishes nothing.
    fn publish(&self, describe: &dyn Fn(&[Change]) -> String) -> Result<(Vec<Change>, Option<String>), Failure>;
    /// Records each node of the canvas in turn, as its owner sees it.
    fn film(&self, nodes: &[String]) -> Result<(), Failure>;
    /// Shows the canvas to its owner and waits until they are signed in, where a publish has to run under a saved
    /// sign-in; answers what now holds it.
    fn sign_in(&self) -> Result<String, Failure>;
}
