use crate::application::ports::{RequestTarget, Claim, HistoryIdentity, State, Write};
use crate::domain::wire::{plan_state, sidecar_request};
use agent_api_agent::requests::{ApprovalAnswerParams, Decision};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, path::Path};

pub struct Store(Connection);

#[derive(Clone, Debug)]
pub struct Track {
    pub chat: String,
    pub turn: String,
    pub user_message: String,
    pub thread: String,
    pub rca_turn: String,
}

#[derive(Default)]
pub struct TurnPresentation {
    pub config: Option<Value>,
    pub provider_events: bool,
}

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
            );
            CREATE TABLE IF NOT EXISTS tracks (
                chat TEXT NOT NULL, turn TEXT NOT NULL, user_message TEXT NOT NULL,
                thread TEXT NOT NULL, rca_turn TEXT NOT NULL, finished INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (chat, turn)
            );
            CREATE TABLE IF NOT EXISTS turn_configs (
                turn TEXT PRIMARY KEY, config TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS approvals (
                id INTEGER PRIMARY KEY AUTOINCREMENT, chat TEXT NOT NULL, turn TEXT NOT NULL,
                approval TEXT NOT NULL, params TEXT, method TEXT NOT NULL DEFAULT 'toolApproval',
                UNIQUE(chat, turn, approval)
            );",
        )
        .map_err(text)?;
        let has_method: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('approvals') WHERE name = 'method')",
            [], |row| row.get(0),
        ).map_err(text)?;
        if !has_method {
            db.execute("ALTER TABLE approvals ADD COLUMN method TEXT NOT NULL DEFAULT 'toolApproval'", []).map_err(text)?;
        }
        Ok(Store(db))
    }

    pub fn track(&self, turn: &Track) -> Result<bool, String> {
        self.0.execute("INSERT INTO tracks (chat, turn, user_message, thread, rca_turn) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
            params![turn.chat, turn.turn, turn.user_message, turn.thread, turn.rca_turn]).map_err(text)?;
        self.0
            .query_row(
                "SELECT finished = 0 FROM tracks WHERE chat = ?1 AND turn = ?2",
                params![turn.chat, turn.turn],
                |row| row.get(0),
            )
            .map_err(text)
    }

    pub fn plan_declined(&self, track: &Track) -> Result<bool, String> {
        // A declination becomes eligible for follow-up only after RCA has acknowledged it.
        let mut statement = self.0.prepare(
            "SELECT approvals.approval, commands.request
             FROM approvals JOIN commands ON commands.kind = 'approval-reply'
                 AND commands.id = CAST(-approvals.id AS TEXT)
             WHERE approvals.chat = ?1 AND approvals.turn = ?2
                 AND approvals.method = 'exitPlanMode' AND commands.result IS NOT NULL",
        ).map_err(text)?;
        let rows = statement.query_map(params![track.chat, track.turn], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        }).map_err(text)?;
        for row in rows {
            let (approval, fingerprint) = row.map_err(text)?;
            let params = ApprovalAnswerParams { thread: track.thread.clone(), approval, decision: Decision::Decline };
            let request = json!({"params":params.to_value(),"context":null});
            if fingerprint == Sha256::digest(request.to_string()).as_slice() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn tracks(&self) -> Result<Vec<Track>, String> {
        let mut statement = self
            .0
            .prepare(
                "SELECT chat, turn, user_message, thread, rca_turn FROM tracks WHERE finished = 0",
            )
            .map_err(text)?;
        let rows = statement
            .query_map([], |row| {
                Ok(Track {
                    chat: row.get(0)?,
                    turn: row.get(1)?,
                    user_message: row.get(2)?,
                    thread: row.get(3)?,
                    rca_turn: row.get(4)?,
                })
            })
            .map_err(text)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(text)
    }

    pub fn turn_presentation(&self, turn: &str) -> Result<TurnPresentation, String> {
        let config: Option<String> = self
            .0
            .query_row(
                "SELECT config FROM turn_configs WHERE turn = ?1",
                [turn],
                |row| row.get(0),
            )
            .optional()
            .map_err(text)?;
        turn_presentation(config.as_deref())
    }

    pub fn delivered(&mut self, turn: &Track, seq: u64, finished: bool) -> Result<(), String> {
        let tx = self.0.transaction().map_err(text)?;
        advance_cursor(&tx, &turn.chat, seq)?;
        if finished {
            tx.execute(
                "UPDATE tracks SET finished = 1 WHERE chat = ?1 AND turn = ?2",
                params![turn.chat, turn.turn],
            )
            .map_err(text)?;
            tx.execute("UPDATE approvals SET params = NULL WHERE chat = ?1 AND turn = ?2",
                params![turn.chat, turn.turn]).map_err(text)?;
        }
        tx.commit().map_err(text)
    }

    pub fn open_request(
        &mut self, track: &Track, seq: u64, approval: &str, method: &str, request: &Value,
    ) -> Result<Option<Value>, String> {
        let tx = self.0.transaction().map_err(text)?;
        tx.execute(
            "INSERT INTO approvals (chat,turn,approval,method,params) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(chat,turn,approval) DO NOTHING",
            params![track.chat, track.turn, approval, method, request.to_string()],
        ).map_err(text)?;
        let (id, method, params): (i64, String, Option<String>) = tx.query_row(
            "SELECT id,method,params FROM approvals WHERE chat = ?1 AND turn = ?2 AND approval = ?3",
            params![track.chat, track.turn, approval], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).map_err(text)?;
        advance_cursor(&tx, &track.chat, seq)?;
        tx.commit().map_err(text)?;
        params.map(|raw| serde_json::from_str(&raw).map(|params| sidecar_request(-id, &method, params)).map_err(text)).transpose()
    }

    pub fn pending_requests(&self) -> Result<Vec<Value>, String> {
        let mut query = self.0.prepare(
            "SELECT id,method,params FROM approvals WHERE params IS NOT NULL ORDER BY id",
        ).map_err(text)?;
        let rows = query.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))).map_err(text)?;
        let mut frames = Vec::new();
        for row in rows {
            let (id, method, raw) = row.map_err(text)?;
            let params: Value = serde_json::from_str(&raw).map_err(text)?;
            if method == "exitPlanMode" {
                frames.push(plan_state(field(&params, "sessionId")?, Some(field(&params["toolInput"], "plan")?)));
            }
            frames.push(sidecar_request(-id, &method, params));
        }
        Ok(frames)
    }

    pub fn close_request(&self, track: &Track, approval: &str) -> Result<(), String> {
        self.0.execute(
            "UPDATE approvals SET params = NULL WHERE chat = ?1 AND turn = ?2 AND approval = ?3",
            params![track.chat, track.turn, approval],
        ).map_err(text)?;
        Ok(())
    }

    pub fn checkout_head(
        &self,
        repo: &str,
        path: &str,
        branch: &str,
        head: Option<&str>,
    ) -> Result<Option<String>, String> {
        let mut query = self
            .0
            .prepare(
                "SELECT json_extract(result, '$.path'), json_extract(result, '$.head') FROM commands
             WHERE kind = 'workspace' AND json_extract(result, '$.repo') = ?1
               AND json_extract(result, '$.branch') = ?2 AND (?3 IS NULL OR json_extract(result, '$.head') = ?3)",
            )
            .map_err(text)?;
        let paths = query
            .query_map(params![repo, branch, head], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(text)?;
        for recorded in paths {
            let (recorded, head) = recorded.map_err(text)?;
            if recorded == path
                || std::fs::canonicalize(path).is_ok_and(|right| {
                    std::fs::canonicalize(recorded).is_ok_and(|left| left == right)
                })
            {
                return Ok(Some(head));
            }
        }
        Ok(None)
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
        advance_cursor(&self.0, chat, seq)
    }
}

fn turn_presentation(raw: Option<&str>) -> Result<TurnPresentation, String> {
    let Some(raw) = raw else {
        return Ok(TurnPresentation::default());
    };
    let stored: Value = serde_json::from_str(raw).map_err(text)?;
    if stored["providerEvents"] == true {
        Ok(TurnPresentation {
            config: stored.get("config").cloned(),
            provider_events: true,
        })
    } else {
        Ok(TurnPresentation {
            config: Some(stored),
            provider_events: false,
        })
    }
}

fn advance_cursor(db: &Connection, chat: &str, seq: u64) -> Result<(), String> {
    db.execute(
        "INSERT INTO cursors (chat, delivered) VALUES (?1, ?2)
         ON CONFLICT(chat) DO UPDATE SET delivered = MAX(delivered, excluded.delivered)",
        params![chat, seq],
    )
    .map(|_| ())
    .map_err(text)
}

fn name(kind: Write) -> &'static str {
    match kind {
        Write::Workspace => "workspace",
        Write::Chat => "chat",
        Write::Turn => "turn",
        Write::Rollback => "rollback",
        Write::Cancel => "cancel",
        Write::Steer => "steer",
        Write::ApprovalReply => "approval-reply",
        Write::InputReply => "input-reply",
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

    fn complete(
        &mut self,
        kind: Write,
        id: &str,
        result: &Value,
        context: &Value,
    ) -> Result<(), String> {
        let tx = self.0.transaction().map_err(text)?;
        let changed = tx
            .execute(
                "UPDATE commands SET result = ?3 WHERE kind = ?1 AND id = ?2 AND result IS NULL",
                params![name(kind), id, result.to_string()],
            )
            .map_err(text)?;
        if changed != 1 {
            return Err("Conductor command is not pending".into());
        }
        if kind == Write::Turn {
            let chat = field(context, "chat")?;
            let user_message = field(context, "user_message")?;
            let thread = field(result, "thread")?;
            let rca_turn = field(result, "turn")?;
            tx.execute(
                "INSERT INTO tracks (chat, turn, user_message, thread, rca_turn) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![chat, id, user_message, thread, rca_turn],
            ).map_err(text)?;
            let config = &context["config"];
            if config.is_object() {
                tx.execute(
                    "INSERT INTO turn_configs (turn, config) VALUES (?1, ?2)",
                    params![
                        id,
                        json!({"config":config,"providerEvents":true}).to_string()
                    ],
                )
                .map_err(text)?;
            }
        }
        if matches!(kind, Write::ApprovalReply | Write::InputReply) {
            let id = id.parse::<i64>().map_err(text)?;
            tx.execute("UPDATE approvals SET params = NULL WHERE id = -?1", [id]).map_err(text)?;
        }
        tx.commit().map_err(text)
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

    fn request_target(&self, id: i64) -> Result<Option<RequestTarget>, String> {
        self.0.query_row(
            "SELECT tracks.thread, approvals.approval, approvals.params IS NOT NULL AND tracks.finished = 0,
                    approvals.method = 'askUserQuestion', json_array_length(approvals.params, '$.questions'),
                    approvals.method = 'exitPlanMode'
             FROM approvals JOIN tracks ON tracks.chat = approvals.chat AND tracks.turn = approvals.turn
             WHERE approvals.id = -?1", [id], |row| Ok(RequestTarget {
                thread: row.get(0)?, request: row.get(1)?, pending: row.get(2)?, question: row.get(3)?, question_count: row.get(4)?,
                plan: row.get(5)?,
            }),
        ).optional().map_err(text)
    }

    fn active_turn(&self, chat: &str, thread: &str) -> Result<Option<String>, String> {
        self.0.query_row(
            "SELECT rca_turn FROM tracks WHERE chat = ?1 AND thread = ?2 AND finished = 0",
            params![chat, thread],
            |row| row.get(0),
        ).optional().map_err(text)
    }

    fn history_identities(&self, chat: &str) -> Result<HashMap<String, HistoryIdentity>, String> {
        let mut query = self
            .0
            .prepare("SELECT tracks.rca_turn, tracks.turn, tracks.user_message, turn_configs.config
                      FROM tracks LEFT JOIN turn_configs ON tracks.turn = turn_configs.turn WHERE tracks.chat = ?1")
            .map_err(text)?;
        let rows = query
            .query_map([chat], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .map_err(text)?;
        rows.map(|row| {
            let (rca_turn, turn, user_message, raw) = row.map_err(text)?;
            let presentation = turn_presentation(raw.as_deref())?;
            let provider_config = presentation.config.filter(|_| presentation.provider_events);
            Ok((
                rca_turn,
                HistoryIdentity {
                    turn,
                    user_message,
                    provider_config,
                },
            ))
        })
        .collect()
    }
}

fn field<'a>(object: &'a Value, key: &str) -> Result<&'a str, String> {
    object[key]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("Missing Conductor turn field {key}"))
}
