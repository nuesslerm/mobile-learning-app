use serde::Deserialize;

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
    /// A pass with this hash is on this machine.
    #[serde(default)]
    pub saved: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Graph {
    pub files: Vec<String>,
    pub targets: Vec<Target>,
}
