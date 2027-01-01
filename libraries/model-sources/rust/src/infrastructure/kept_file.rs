use crate::application::ports::{Answer, Kept};
use std::path::PathBuf;

/// The last answer as a JSON file, replaced in one step so that a reader never sees half of it.
pub struct KeptFile {
    path: PathBuf,
}

impl KeptFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        KeptFile { path: path.into() }
    }
}

impl Kept for KeptFile {
    fn read(&self) -> Option<Answer> {
        serde_json::from_slice(&std::fs::read(&self.path).ok()?).ok()
    }

    fn write(&self, answer: &Answer) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.path.display());
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let half = self.path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&half, serde_json::to_vec(answer).map_err(|e| e.to_string())?).map_err(fail)?;
        std::fs::rename(&half, &self.path).map_err(fail)
    }
}
