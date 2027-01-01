//! The directory a run that named none works in: laid out from the files it was sent, read back for what the run changed, and kept for the
//! later turns of its session.
use crate::application::ports::runs::AttachedFile;
use crate::domain::settings::Settings;
use remote_chat_agent_core::application::ports::{IdSource, WorkspaceFiles};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use super::read_text;

const MAX_FILES: usize = 400;
const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

const SESSION_MARKER: &str = ".rca-session";
/// Who asked for the session (the run's `caller`), so a caller can drop everything it made: `purge`.
const CALLER_MARKER: &str = ".rca-caller";
/// What the caller has of a session's directory after its last turn (path and digest of each file): the baseline of the next turn, so
/// a file a background task makes between turns comes back with that turn.
const BASELINE: &str = ".rca-baseline";

/// FNV-1a, stable between builds, since the baseline is read by a later one.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3))
}

/// How long the directory of a finished session is kept for a later turn: `RCA_SESSION_TTL_HOURS`, a day by default.
fn session_ttl(settings: &Settings) -> Duration {
    Duration::from_secs(settings.session_ttl_hours * 3600)
}

/// The directory of a run that named none: the attached files, in a place opencode shares with this service. It is removed when the
/// run ends, unless the run produced a session, whose later turns need the same directory: that one is kept, marked with the session
/// id, for `session_ttl`.
pub(super) struct Staged {
    fs: Arc<dyn WorkspaceFiles>,
    pub(super) dir: PathBuf,
    /// What each file held before the run, to tell what it changed.
    originals: HashMap<String, u64>,
    /// What the last `changes` saw, which is what the caller was given and so the next turn's baseline.
    delivered: HashMap<String, u64>,
    keep: bool,
}

fn within_limits(files: &[AttachedFile]) -> Result<(), String> {
    if files.len() > MAX_FILES || files.iter().map(|f| f.content.len()).sum::<usize>() > MAX_FILE_BYTES {
        return Err(format!("at most {MAX_FILES} files and {MAX_FILE_BYTES} bytes of content"));
    }
    Ok(())
}

impl Staged {
    pub(super) fn create(fs: Arc<dyn WorkspaceFiles>, files: &[AttachedFile], settings: &Settings, ids: &dyn IdSource) -> Result<Self, String> {
        within_limits(files)?;
        sweep(fs.as_ref(), settings);
        let dir = settings.ask_root.join(ids.uuid());
        fs.create_dir(&dir).map_err(|e| format!("cannot stage the files: {e}"))?;
        let mut staged = Self { fs, dir, originals: HashMap::new(), delivered: HashMap::new(), keep: false };
        staged.lay(files)?;
        staged.originals = staged.snapshot().iter().map(|(path, bytes)| (path.clone(), digest(bytes))).collect();
        Ok(staged)
    }

    /// The directory `session` ran in, with `files` laid over it.
    pub(super) fn resume(fs: Arc<dyn WorkspaceFiles>, session: &str, files: &[AttachedFile], settings: &Settings) -> Result<Self, String> {
        within_limits(files)?;
        let found = fs.list(&settings.ask_root).into_iter().find(|dir| read_text(fs.as_ref(), &dir.join(SESSION_MARKER)).is_some_and(|id| id.trim() == session));
        let dir = found.ok_or_else(|| format!("session {session} is unknown here or its files expired (kept for {} h)", session_ttl(settings).as_secs() / 3600))?;
        let mut staged = Self { fs, dir, originals: HashMap::new(), delivered: HashMap::new(), keep: true };
        staged.lay(files)?;
        // what the caller has: the last turn's delivered state (a directory from before the baseline is taken as it stands) with the
        // files it sent now laid over it
        staged.originals = match read_text(staged.fs.as_ref(), &staged.dir.join(BASELINE)).and_then(|t| serde_json::from_str::<HashMap<String, u64>>(&t).ok()) {
            Some(mut delivered) => {
                for file in files {
                    delivered.insert(file.path.clone(), digest(&file.content));
                }
                delivered
            }
            None => staged.snapshot().iter().map(|(path, bytes)| (path.clone(), digest(bytes))).collect(),
        };
        Ok(staged)
    }

    fn lay(&self, files: &[AttachedFile]) -> Result<(), String> {
        for file in files {
            let relative = std::path::Path::new(&file.path);
            if file.path.is_empty() || !relative.components().all(|c| matches!(c, std::path::Component::Normal(_))) || file.path == SESSION_MARKER || file.path == CALLER_MARKER || file.path == BASELINE {
                return Err(format!("file path {:?} must be relative and stay inside the directory", file.path));
            }
            let target = self.dir.join(relative);
            if let Some(parent) = target.parent() {
                self.fs.create_dir(parent).map_err(|e| format!("cannot stage {}: {e}", file.path))?;
            }
            self.fs.write(&target, &file.content).map_err(|e| format!("cannot stage {}: {e}", file.path))?;
        }
        Ok(())
    }

    /// Removes what opencode installed for the plugins and tools of the project (see `generated`): tens of megabytes a directory, kept
    /// for a day with the session, and installed again from the npm cache when a later turn boots the directory.
    pub(super) fn prune_generated(&self) {
        for relative in [".opencode/node_modules", ".opencode/package.json", ".opencode/package-lock.json", ".opencode/bun.lock", ".opencode/bun.lockb", ".opencode/.gitignore"] {
            // a file the caller sent is theirs, and its removal would come back as a deletion
            if self.originals.contains_key(relative) {
                continue;
            }
            self.fs.remove(&self.dir.join(relative));
        }
    }

    /// Marks the directory as the session's and keeps it.
    pub(super) fn remember(&mut self, session: &str, caller: &str) {
        if self.fs.write(&self.dir.join(SESSION_MARKER), session.as_bytes()).is_ok() {
            self.keep = true;
            let _ = self.fs.write(&self.dir.join(CALLER_MARKER), caller.as_bytes());
            let _ = self.fs.write(&self.dir.join(BASELINE), serde_json::to_string(&self.delivered).unwrap_or_default().as_bytes());
        }
    }

    fn snapshot(&self) -> HashMap<String, Vec<u8>> {
        self.fs
            .files_under(&self.dir)
            .into_iter()
            .filter_map(|(path, bytes)| Some((path.strip_prefix(&self.dir).ok()?.to_string_lossy().into_owned(), bytes)))
            .filter(|(name, _)| name != SESSION_MARKER && name != CALLER_MARKER && name != BASELINE)
            .collect()
    }

    /// The paths of `changes`, without taking the files for delivered.
    pub(super) fn changed_paths(&self) -> Vec<String> {
        let now: HashMap<String, u64> = self.snapshot().iter().map(|(path, bytes)| (path.clone(), digest(bytes))).collect();
        let made = now.iter().filter(|(path, held)| self.originals.get(*path).map_or(!generated(path), |before| before != *held)).map(|(path, _)| path);
        let removed = self.originals.keys().filter(|path| !now.contains_key(*path));
        let mut paths: Vec<String> = made.chain(removed).cloned().collect();
        paths.sort();
        paths
    }

    /// The files the run created, rewrote or removed, for a caller that has the real tree: text as `content`, anything else as
    /// `contentBase64`, a removal as `deleted`. Skips what would not fit a reply.
    pub(super) fn changes(&mut self) -> Vec<Value> {
        use base64::Engine;
        let found = self.snapshot();
        self.delivered = found.iter().map(|(path, bytes)| (path.clone(), digest(bytes))).collect();
        let mut changes = Vec::new();
        let mut budget = MAX_FILE_BYTES / 2;
        let mut paths: Vec<&String> = found.keys().chain(self.originals.keys()).collect();
        paths.sort();
        paths.dedup();
        for path in paths {
            match (found.get(path), self.originals.get(path)) {
                (Some(now), Some(before)) if digest(now) == *before => {}
                (Some(_), None) if generated(path) => {}
                (Some(now), _) if now.len() <= budget => {
                    budget -= now.len();
                    changes.push(match std::str::from_utf8(now) {
                        Ok(text) => json!({ "path": path, "content": text }),
                        Err(_) => json!({ "path": path, "contentBase64": base64::engine::general_purpose::STANDARD.encode(now) }),
                    });
                }
                (None, Some(_)) => changes.push(json!({ "path": path, "deleted": true })),
                // too big for the reply: not delivered, so not part of what the caller has
                (Some(_), _) => {
                    self.delivered.remove(path);
                }
                _ => {}
            }
        }
        changes
    }
}

/// What opencode makes in a project directory by itself: the dependencies of its plugins and tools and the files that install keeps.
/// They are not the run's work, and a `node_modules` would use up the reply's budget before a file that is.
fn generated(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules" || part == ".git") || matches!(path, ".opencode/.gitignore" | ".opencode/package.json" | ".opencode/bun.lock" | ".opencode/bun.lockb" | ".opencode/package-lock.json")
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.keep {
            self.fs.remove(&self.dir);
        }
    }
}

fn session_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// Drops every kept directory `caller` made, and says how many: a test that is done with its sessions says so instead of waiting for the
/// expiry. An empty or unknown caller drops nothing.
pub(super) fn purge(fs: &dyn WorkspaceFiles, settings: &Settings, caller: &str) -> usize {
    if caller.is_empty() {
        return 0;
    }
    let mut dropped = 0;
    for dir in fs.list(&settings.ask_root) {
        let theirs = read_text(fs, &dir.join(CALLER_MARKER)).is_some_and(|c| c.trim() == caller);
        if theirs && read_text(fs, &dir.join(SESSION_MARKER)).is_some_and(|id| session_id(id.trim())) {
            fs.remove(&dir);
            dropped += 1;
        }
    }
    dropped
}

/// Removes the kept directories of sessions older than the TTL. A timer calls it as well as every run, so an idle service lets go of the disk too.
pub(super) fn sweep(fs: &dyn WorkspaceFiles, settings: &Settings) {
    let ttl = session_ttl(settings);
    for dir in fs.list(&settings.ask_root) {
        if fs.age(&dir.join(SESSION_MARKER)).is_some_and(|age| age > ttl) {
            fs.remove(&dir);
        }
    }
}
