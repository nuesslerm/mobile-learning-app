//! The one reader of Cargo manifests for the repo checks. A file is read and parsed once per process while its size and modification time hold,
//! so the checks of one `wf check` run share the work instead of each parsing the same few hundred manifests.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use toml::Value;

type Entry = (SystemTime, u64, Option<Value>);

static CACHE: Mutex<Option<HashMap<PathBuf, Entry>>> = Mutex::new(None);

/// The manifest at `path`; `None` when it cannot be read or parsed.
pub(crate) fn read(path: &Path) -> Option<Value> {
    let meta = std::fs::metadata(path).ok()?;
    let stamp = (meta.modified().ok()?, meta.len());
    let mut guard = CACHE.lock().ok()?;
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some((time, len, parsed)) = cache.get(path) {
        if (*time, *len) == stamp {
            return parsed.clone();
        }
    }
    let parsed = std::fs::read_to_string(path).ok().and_then(|text| text.parse::<Value>().ok());
    cache.insert(path.to_path_buf(), (stamp.0, stamp.1, parsed.clone()));
    parsed
}

/// The `Cargo.toml` of the directory `dir` under `root`.
pub(crate) fn read_dir(root: &Path, dir: &Path) -> Option<Value> {
    read(&root.join(dir).join("Cargo.toml"))
}
