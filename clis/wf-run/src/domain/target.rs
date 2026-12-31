use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Build,
    Check,
    Test,
    /// Looks at what is deployed, so no saved pass says anything about now.
    Deployment,
}

impl Kind {
    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "build" => Some(Kind::Build),
            "check" => Some(Kind::Check),
            "test" => Some(Kind::Test),
            _ => None,
        }
    }
}

/// A test of a deployed service.
#[derive(Clone, Debug, Deserialize)]
pub struct Deployment {
    /// The crate the test is in, and its directory.
    #[serde(rename = "crate")]
    pub name: String,
    pub dir: String,
    /// The package that is deployed.
    pub owner: String,
}

/// One thing the engine can run, with everything it reads. `files` are positions in `Graph::files`.
#[derive(Clone, Debug, Deserialize)]
pub struct Target {
    pub id: String,
    pub package: String,
    pub dir: String,
    pub kind: Kind,
    pub files: Vec<u32>,
    /// Positions of the npm packages it reads; what matters here is whether it reads any.
    #[serde(default)]
    pub packages: Vec<u32>,
    /// Commands whose output is part of what it reads, such as a compiler's version or a slice of a lock file.
    #[serde(default)]
    pub runtime: Vec<String>,
    /// The same for as long as nothing it reads changes. Empty for a graph listed without hashes.
    #[serde(default)]
    pub hash: String,
    /// `lint`, `typecheck`, `unit`, `flow`, `integration` or `e2e`: what CI runs.
    #[serde(default)]
    pub suite: Option<String>,
    /// Why CI does not run this check or test.
    #[serde(default)]
    pub local: Option<String>,
    /// It lists what it reads, so the engine does not have to guess.
    #[serde(default)]
    pub inputs: bool,
    /// Its own patterns that search the whole repository; a named input's are not listed.
    #[serde(default)]
    pub everywhere: Vec<String>,
    /// Its own patterns for files of a package inside its folder, which match nothing.
    #[serde(default)]
    pub nested: Vec<String>,
    /// `language:rust`, `ring:domain`: for filters and reports.
    #[serde(default)]
    pub tags: Vec<String>,
    /// `linux` or `macos`.
    #[serde(default = "linux")]
    pub machine: String,
    /// What must be installed beside the workspace. None when the target does not say.
    #[serde(default)]
    pub tools: Option<BTreeSet<String>>,
    /// What must be built before it, on another machine.
    #[serde(default)]
    pub after: Option<String>,
    /// Nothing else runs on the machine at the same time.
    #[serde(default)]
    pub alone: bool,
    /// Set when the target builds a test of what is deployed.
    #[serde(default)]
    pub deployment: Option<Deployment>,
    /// A pass with this hash is on this machine.
    #[serde(default)]
    pub saved: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Graph {
    pub files: Vec<String>,
    pub targets: Vec<Target>,
}

fn linux() -> String {
    "linux".into()
}
