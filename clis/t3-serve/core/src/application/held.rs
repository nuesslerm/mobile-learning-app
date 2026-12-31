//! What the server keeps in memory between calls.
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// What the settings and the accounts rows keep between calls: the login session each provider instance has (its id and method), and a lock that
/// makes a settings update one read and one write.
#[derive(Default)]
pub struct Held {
    pub(crate) preview_controllers: Mutex<std::collections::HashSet<String>>,
    sessions: Mutex<HashMap<String, (String, String)>>,
    pub(crate) settings: Mutex<()>,
    /// Makes a view-preference update one read and one write.
    pub(crate) view_preferences: Mutex<()>,
    pub(crate) workspace_edits: Mutex<()>,
    /// Makes the first signing key of attachment and asset URLs one read and one write.
    pub(crate) signing: Mutex<()>,
    /// Makes a project's lookup by its folder and its making one step, so two calls for the same folder make one project.
    pub(crate) projects: Mutex<()>,
    /// The review guides being written or that failed, by pull request (`Running` and `Failed` as T3's run union has them).
    pub(crate) guide_runs: Mutex<HashMap<String, Value>>,
    /// The pull request refresh epoch: an invalidate that tells readers bumps it, and the refresh stream sends each new value.
    refreshes: std::sync::atomic::AtomicU64,
    /// The host readings the resource history rows answer from; each read of a history takes one more, so the ring holds what was asked for.
    pub(crate) telemetry: Mutex<VecDeque<crate::application::host::desktop_admin::Reading>>,
}

impl Held {
    pub(crate) fn bump_refresh(&self) {
        self.refreshes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    pub(crate) fn refresh_epoch(&self) -> u64 {
        self.refreshes.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(crate) fn session(&self, instance: &str) -> Option<(String, String)> {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(instance).cloned()
    }

    pub(crate) fn keep(&self, instance: &str, auth: &str, method: &str) {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner()).insert(instance.into(), (auth.into(), method.into()));
    }

    pub(crate) fn forget(&self, instance: &str) {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner()).remove(instance);
    }
}
