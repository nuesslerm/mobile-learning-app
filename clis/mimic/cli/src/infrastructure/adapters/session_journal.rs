use mimic_proxy_core::application::{device_session::RestorePoint, ports::SessionJournal};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const SCHEMA: u8 = 1;
const POINT: &str = "restore.json";

pub struct FileJournal {
    dir: PathBuf,
    target: String,
    _lock: File,
}

#[derive(Serialize, Deserialize)]
struct Entry<Target, Point> {
    schema: u8,
    target: Target,
    point: Point,
}

impl FileJournal {
    pub fn open(dir: &Path, target: String) -> Result<Self, String> {
        DirBuilder::new().recursive(true).mode(0o700).create(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join("session.lock");
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o600)
            .open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        lock.try_lock().map_err(|e| format!("Could not lock {}: {e}", path.display()))?;
        Ok(Self { dir: dir.to_path_buf(), target, _lock: lock })
    }

    fn error(&self, error: impl std::fmt::Display) -> String {
        format!("{}: {error}", self.dir.join(POINT).display())
    }

    fn sync(&self) -> Result<(), String> {
        File::open(&self.dir).and_then(|dir| dir.sync_all()).map_err(|e| self.error(e))
    }
}

impl<Proxy: Serialize + DeserializeOwned> SessionJournal<Proxy> for FileJournal {
    fn load(&mut self) -> Result<Option<RestorePoint<Proxy>>, String> {
        let path = self.dir.join(POINT);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(self.error(e)),
        };
        let entry: Entry<String, RestorePoint<Proxy>> = serde_json::from_slice(&bytes).map_err(|e| self.error(e))?;
        if entry.schema != SCHEMA || entry.target != self.target {
            return Err(self.error("The journal version or device target differs"));
        }
        Ok(Some(entry.point))
    }

    fn save(&mut self, point: &RestorePoint<Proxy>) -> Result<(), String> {
        let path = self.dir.join(POINT);
        let draft = self.dir.join("restore.pending");
        let entry = Entry { schema: SCHEMA, target: &self.target, point };
        let bytes = serde_json::to_vec(&entry).map_err(|e| self.error(e))?;

        match fs::remove_file(&draft) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(self.error(e)),
        }
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&draft).map_err(|e| self.error(e))?;
        file.write_all(&bytes).and_then(|()| file.sync_all()).map_err(|e| self.error(e))?;
        fs::rename(&draft, &path).map_err(|e| self.error(e))?;
        self.sync()
    }

    fn clear(&mut self) -> Result<(), String> {
        fs::remove_file(self.dir.join(POINT)).map_err(|e| self.error(e))?;
        self.sync()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_device_journal_when_the_owner_exits_then_the_state_is_persisted_and_locked_to_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session");
        let point = RestorePoint { proxy: Some("old proxy".to_string()), certificate: "sha256:example".into(), was_trusted: false };

        let mut journal = FileJournal::open(&path, "simulator-one".into()).unwrap();
        journal.save(&point).unwrap();
        assert!(FileJournal::open(&path, "simulator-one".into()).is_err());
        drop(journal);

        let mut other = FileJournal::open(&path, "simulator-two".into()).unwrap();
        assert!(SessionJournal::<Option<String>>::load(&mut other).is_err());
        drop(other);

        let mut journal = FileJournal::open(&path, "simulator-one".into()).unwrap();
        assert_eq!(journal.load().unwrap(), Some(point));
        SessionJournal::<Option<String>>::clear(&mut journal).unwrap();
        assert_eq!(SessionJournal::<Option<String>>::load(&mut journal).unwrap(), None);
    }
}
