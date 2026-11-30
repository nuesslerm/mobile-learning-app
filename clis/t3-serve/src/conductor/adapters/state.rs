use crate::conductor::application::ports::{Claim, State, Write};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let db = Connection::open(path).map_err(text)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS commands (
                kind TEXT NOT NULL, id TEXT NOT NULL, request BLOB NOT NULL, result TEXT,
                PRIMARY KEY (kind, id)
            );
            CREATE TABLE IF NOT EXISTS cursors (
                chat TEXT PRIMARY KEY, delivered INTEGER NOT NULL
            );",
        )
        .map_err(text)?;
        Ok(Store(db))
    }

    pub fn cursor(&self, chat: &str) -> Result<u64, String> {
        self.0
            .query_row(
                "SELECT delivered FROM cursors WHERE chat = ?1",
                [chat],
                |row| row.get(0),
            )
            .optional()
            .map(|seq| seq.unwrap_or(0))
            .map_err(text)
    }

    pub fn acknowledge(&mut self, chat: &str, seq: u64) -> Result<(), String> {
        self.0
            .execute(
                "INSERT INTO cursors (chat, delivered) VALUES (?1, ?2)
             ON CONFLICT(chat) DO UPDATE SET delivered = MAX(delivered, excluded.delivered)",
                params![chat, seq],
            )
            .map(|_| ())
            .map_err(text)
    }
}

fn name(kind: Write) -> &'static str {
    match kind {
        Write::Workspace => "workspace",
        Write::Chat => "chat",
        Write::Turn => "turn",
    }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl State for Store {
    fn claim(&mut self, kind: Write, id: &str, request: &Value) -> Result<Claim, String> {
        let key = name(kind);
        let fingerprint = Sha256::digest(request.to_string());
        let inserted = self.0.execute(
            "INSERT INTO commands (kind, id, request) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
            params![key, id, fingerprint.as_slice()],
        ).map_err(text)?;
        if inserted == 1 {
            return Ok(Claim::Acquired);
        }
        let (recorded, result): (Vec<u8>, Option<String>) = self
            .0
            .query_row(
                "SELECT request, result FROM commands WHERE kind = ?1 AND id = ?2",
                [key, id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(text)?;
        if recorded != fingerprint.as_slice() {
            return Ok(Claim::Conflict);
        }
        match result {
            Some(result) => serde_json::from_str(&result)
                .map(Claim::Completed)
                .map_err(text),
            None => Ok(Claim::Pending),
        }
    }

    fn complete(&mut self, kind: Write, id: &str, result: &Value) -> Result<(), String> {
        let changed = self
            .0
            .execute(
                "UPDATE commands SET result = ?3 WHERE kind = ?1 AND id = ?2 AND result IS NULL",
                params![name(kind), id, result.to_string()],
            )
            .map_err(text)?;
        if changed == 1 {
            Ok(())
        } else {
            Err("Conductor command is not pending".into())
        }
    }

    fn result(&self, kind: Write, id: &str) -> Result<Option<Value>, String> {
        let result: Option<Option<String>> = self
            .0
            .query_row(
                "SELECT result FROM commands WHERE kind = ?1 AND id = ?2",
                [name(kind), id],
                |row| row.get(0),
            )
            .optional()
            .map_err(text)?;
        result
            .flatten()
            .map(|raw| serde_json::from_str(&raw).map_err(text))
            .transpose()
    }
}
