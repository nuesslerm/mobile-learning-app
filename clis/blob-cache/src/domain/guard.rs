use std::fmt;

/// A tool whose version is in every target's hash: what runs here, and what `mise.toml` pins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub found: Option<String>,
    pub pinned: Option<String>,
}

impl Tool {
    fn is_pinned(&self) -> bool {
        let bare = |v: &str| v.trim().trim_start_matches('v').to_string();
        matches!((&self.found, &self.pinned), (Some(found), Some(pinned)) if bare(found) == bare(pinned))
    }
}

/// What the caller found out about this checkout and toolchain; the decision below does no looking itself.
#[derive(Clone, Debug)]
pub struct WriteFacts {
    /// Every path git reports as changed, staged or untracked.
    pub changed: Vec<String>,
    /// Whether `HEAD` is an ancestor of `origin/dev`; `None` when git could not say.
    pub head_on_origin_dev: Option<bool>,
    pub tools: Vec<Tool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Dirty { files: Vec<String> },
    OffDev,
    ToolUnpinned(Tool),
}

impl Refusal {
    pub fn reason(&self) -> &'static str {
        match self {
            Refusal::Dirty { .. } => "dirty",
            Refusal::OffDev => "not-on-dev",
            Refusal::ToolUnpinned(_) => "tools-unpinned",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.reason())?;
        match self {
            Refusal::Dirty { files } => write!(f, "the work tree has changes: {}", files.iter().take(5).cloned().collect::<Vec<_>>().join("; ")),
            Refusal::OffDev => f.write_str("HEAD is not known to be an ancestor of origin/dev"),
            Refusal::ToolUnpinned(Tool { name, found: Some(found), pinned: Some(pinned) }) => write!(f, "{name} {found} is not the pinned {pinned}"),
            Refusal::ToolUnpinned(Tool { name, found: None, .. }) => write!(f, "{name} is not installed"),
            Refusal::ToolUnpinned(Tool { name, pinned: None, .. }) => write!(f, "mise.toml pins no {name}"),
        }
    }
}

/// Whether this run may write to the shared cache: a first write is kept for days, so only a clean checkout of a commit on the
/// trunk, running the pinned tools (their versions are in every target hash), may seed it. The first refusal is the one reported.
pub fn write_allowed(facts: &WriteFacts) -> Result<(), Refusal> {
    if !facts.changed.is_empty() {
        return Err(Refusal::Dirty { files: facts.changed.clone() });
    }
    if facts.head_on_origin_dev != Some(true) {
        return Err(Refusal::OffDev);
    }
    match facts.tools.iter().find(|tool| !tool.is_pinned()) {
        Some(tool) => Err(Refusal::ToolUnpinned(tool.clone())),
        None => Ok(()),
    }
}
