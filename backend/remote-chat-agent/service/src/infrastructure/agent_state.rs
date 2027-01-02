//! The agent API's per-device state as one JSON file (`{scope: {key: value}}`), written beside the target and renamed over it.
use super::ambient::random_hex;
use rca_service_core::infrastructure::StateStore;
use serde_json::{Map, Value};
use service_kit::trace::db_span;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct StateFile {
    path: PathBuf,
    lock: Mutex<()>,
}

impl StateFile {
    pub fn at(path: PathBuf) -> Self {
        Self { path, lock: Mutex::new(()) }
    }

    fn read(&self) -> Map<String, Value> {
        std::fs::read_to_string(&self.path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }
}

impl StateStore for StateFile {
    fn get(&self, scope: &str, key: &str) -> Option<Value> {
        let _span = db_span("agent_state", "get").entered();
        let _held = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read().get(scope)?.get(key).cloned()
    }

    fn scope(&self, scope: &str) -> Map<String, Value> {
        let _span = db_span("agent_state", "scope").entered();
        let _held = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        match self.read().remove(scope) {
            Some(Value::Object(keys)) => keys,
            _ => Map::new(),
        }
    }

    fn set(&self, scope: &str, key: &str, value: Value) -> Result<(), String> {
        let _span = db_span("agent_state", "set").entered();
        let _held = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = self.read();
        let entry = all.entry(scope.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(keys) = entry {
            keys.insert(key.to_string(), value);
        }
        let dir = self.path.parent().ok_or("the state file has no directory")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("agent-state-{}.json.tmp", random_hex(4)));
        std::fs::write(&tmp, Value::Object(all).to_string()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }
}

// Screenshot bytes are immutable. Updating the conversation must not rewrite every other problem's images.
pub struct ReaderFiles {
    index: PathBuf,
    lock: Mutex<()>,
}

impl ReaderFiles {
    pub fn open(index: PathBuf) -> Result<Self, String> {
        let files = Self { index, lock: Mutex::new(()) };
        let mut existing = Self::read(&files.index)?;
        let metadata = existing.remove("reader");
        #[cfg(all(debug_assertions, unix))]
        if let Some(reader) = &metadata {
            super::private_replay::answers(&reader["library"]);
        }
        if !existing.is_empty() {
            for (scope, data) in existing {
                let Value::Object(keys) = data else {
                    return Err("Malformed reader evidence".into());
                };
                files.save(&scope, keys)?;
            }
            let mut manifest = Map::new();
            if let Some(data) = metadata {
                manifest.insert("reader".to_owned(), data);
            }
            Self::replace(&files.index, &manifest)?;
        }
        Ok(files)
    }

    fn path(&self, scope: &str) -> PathBuf {
        if scope == "reader" {
            return self.index.clone();
        }
        // Keep case-sensitive identities separate even on a case-insensitive volume.
        let mut path = self.index.with_extension("sources");
        for chunk in scope.as_bytes().chunks(64) {
            path.push(chunk.iter().map(|b| format!("{b:02x}")).collect::<String>());
        }
        path.with_extension("json")
    }

    fn read(path: &std::path::Path) -> Result<Map<String, Value>, String> {
        match std::fs::read(path) {
            Ok(raw) => serde_json::from_slice(&raw).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn replace(path: &std::path::Path, value: &Map<String, Value>) -> Result<(), String> {
        let dir = path.parent().ok_or("Missing reader directory")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut tmp, &bytes).map_err(|e| e.to_string())?;
        tmp.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn load(&self, scope: &str) -> Result<Map<String, Value>, String> {
        match Self::read(&self.path(scope))?.remove(scope) {
            Some(Value::Object(keys)) => Ok(keys),
            None => Ok(Map::new()),
            _ => Err("Invalid reader state".into()),
        }
    }

    fn save(&self, scope: &str, data: Map<String, Value>) -> Result<(), String> {
        let mut manifest = Map::new();
        manifest.insert(scope.to_owned(), Value::Object(data));
        Self::replace(&self.path(scope), &manifest)?;
        #[cfg(all(debug_assertions, unix))]
        if scope == "reader" {
            super::private_replay::answers(&manifest[scope]["library"]);
        }
        Ok(())
    }

    fn keys(&self, scope: &str) -> Map<String, Value> {
        let _held = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.load(scope).unwrap_or_else(|error| {
            tracing::error!(event = "reader.load_failed", %error);
            Map::new()
        })
    }
}

impl StateStore for ReaderFiles {
    fn get(&self, scope: &str, key: &str) -> Option<Value> {
        let _span = db_span("reader_state", "get").entered();
        self.keys(scope).remove(key)
    }

    fn scope(&self, scope: &str) -> Map<String, Value> {
        let _span = db_span("reader_state", "scope").entered();
        self.keys(scope)
    }

    fn set(&self, scope: &str, key: &str, value: Value) -> Result<(), String> {
        let _span = db_span("reader_state", "set").entered();
        let _held = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut data = if scope == "reader" && key == "library" { Map::new() } else { self.load(scope)? };
        if value.is_null() {
            if data.remove(key).is_none() {
                return Ok(());
            }
            if data.is_empty() && scope != "reader" {
                return std::fs::remove_file(self.path(scope)).map_err(|e| e.to_string());
            }
        } else {
            data.insert(key.to_owned(), value);
        }
        self.save(scope, data)
    }
}

#[cfg(test)]
mod reader_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn given_a_blocked_evidence_directory_when_reopening_then_the_original_capture_is_preserved() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("problems.json");
        let first = StateFile::at(file.clone());
        first.set("root", "shot", json!("image")).unwrap();
        std::fs::write(file.with_extension("sources"), "unavailable").unwrap();

        let failed = ReaderFiles::open(file.clone());

        assert!(failed.is_err());
        assert_eq!(first.get("root", "shot"), Some(json!("image")));
    }

    #[test]
    fn given_stored_screenshots_when_revising_and_deleting_then_other_problems_survive_relaunch() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("problems.json");
        let first = StateFile::at(file.clone());
        first.set("reader", "library", json!({"seq": 7})).unwrap();
        first.set("Case", "same", json!("image-one")).unwrap();
        first.set("case", "same", json!("image-two")).unwrap();

        let store = ReaderFiles::open(file.clone()).unwrap();
        assert_eq!(store.get("Case", "same"), Some(json!("image-one")));
        store.set("reader", "library", json!({"seq": 8})).unwrap();
        store.set("Case", "same", Value::Null).unwrap();
        store.set("other", "shot", json!("new-image")).unwrap();
        drop(store);

        let reopened = ReaderFiles::open(file.clone()).unwrap();
        assert_eq!(reopened.get("reader", "library"), Some(json!({"seq": 8})));
        assert_eq!(reopened.get("case", "same"), Some(json!("image-two")));
        assert!(reopened.get("Case", "same").is_none_or(|v| v.is_null()));
        assert_eq!(reopened.get("other", "shot"), Some(json!("new-image")));
        assert!(!std::fs::read_to_string(file).unwrap().contains("image"));
    }
}
