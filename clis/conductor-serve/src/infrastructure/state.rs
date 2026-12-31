use crate::application::ports::{RequestTarget, Claim, State, Write};
use crate::domain::history::HistoryIdentity;
use crate::domain::wire::{plan_state, sidecar_request};
use agent_api_agent::requests::{ApprovalAnswerParams, Decision};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{ConnectOptions, Connection, Row};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, future::Future, path::Path, sync::{Mutex, MutexGuard, OnceLock}};

pub struct Store(Mutex<SqliteConnection>);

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

/// The `State` port is synchronous and runs on async threads: the query runs on a shared runtime driven from a scoped thread,
/// since `block_on` panics inside another runtime.
pub(super) fn block_on<T: Send, E: Send>(future: impl Future<Output = Result<T, E>> + Send) -> Result<T, E> {
    let span = tracing::info_span!("db", otel.name = "db.conductor.query", otel.kind = "client", db.store = "conductor", db.operation = "query", otel.status_code = tracing::field::Empty).entered();
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("sqlite runtime"));
    let result = std::thread::scope(|scope| scope.spawn(|| runtime.block_on(future)).join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
    if result.is_err() {
        span.record("otel.status_code", "ERROR");
    }
    result
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let options = SqliteConnectOptions::new().filename(path).create_if_missing(true).disable_statement_logging();
        let db = block_on(async {
            let mut db = options.connect().await.map_err(text)?;
            sqlx::raw_sql(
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
            .execute(&mut db)
            .await
            .map_err(text)?;
            let has_method: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pragma_table_info('approvals') WHERE name = 'method')")
                .fetch_one(&mut db)
                .await
                .map_err(text)?;
            if !has_method {
                sqlx::query("ALTER TABLE approvals ADD COLUMN method TEXT NOT NULL DEFAULT 'toolApproval'").execute(&mut db).await.map_err(text)?;
            }
            Ok::<_, String>(db)
        })?;
        Ok(Store(Mutex::new(db)))
    }

    fn conn(&self) -> MutexGuard<'_, SqliteConnection> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn track(&self, turn: &Track) -> Result<bool, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(async {
            sqlx::query("INSERT INTO tracks (chat, turn, user_message, thread, rca_turn) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING")
                .bind(&turn.chat).bind(&turn.turn).bind(&turn.user_message).bind(&turn.thread).bind(&turn.rca_turn)
                .execute(&mut *db).await.map_err(text)?;
            sqlx::query_scalar("SELECT finished = 0 FROM tracks WHERE chat = ?1 AND turn = ?2")
                .bind(&turn.chat).bind(&turn.turn)
                .fetch_one(&mut *db).await.map_err(text)
        })
    }

    pub fn plan_declined(&self, track: &Track) -> Result<bool, String> {
        // A declination becomes eligible for follow-up only after RCA has acknowledged it.
        let mut guard = self.conn();
        let db = &mut *guard;
        let rows: Vec<(String, Vec<u8>)> = block_on(
            sqlx::query_as(
                "SELECT approvals.approval, commands.request
             FROM approvals JOIN commands ON commands.kind = 'approval-reply'
                 AND commands.id = CAST(-approvals.id AS TEXT)
             WHERE approvals.chat = ?1 AND approvals.turn = ?2
                 AND approvals.method = 'exitPlanMode' AND commands.result IS NOT NULL",
            )
            .bind(&track.chat)
            .bind(&track.turn)
            .fetch_all(&mut *db),
        )
        .map_err(text)?;
        for (approval, fingerprint) in rows {
            let params = ApprovalAnswerParams { thread: track.thread.clone(), approval, decision: Decision::Decline };
            let request = json!({"params":params.to_value(),"context":null});
            if fingerprint == Sha256::digest(request.to_string()).as_slice() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn tracks(&self) -> Result<Vec<Track>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let rows: Vec<(String, String, String, String, String)> = block_on(
            sqlx::query_as("SELECT chat, turn, user_message, thread, rca_turn FROM tracks WHERE finished = 0").fetch_all(&mut *db),
        )
        .map_err(text)?;
        Ok(rows
            .into_iter()
            .map(|(chat, turn, user_message, thread, rca_turn)| Track { chat, turn, user_message, thread, rca_turn })
            .collect())
    }

    pub fn turn_presentation(&self, turn: &str) -> Result<TurnPresentation, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let config: Option<String> = block_on(sqlx::query_scalar("SELECT config FROM turn_configs WHERE turn = ?1").bind(turn).fetch_optional(&mut *db)).map_err(text)?;
        turn_presentation(config.as_deref())
    }

    pub fn delivered(&mut self, turn: &Track, seq: u64, finished: bool) -> Result<(), String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(async {
            let mut tx = db.begin().await.map_err(text)?;
            advance_cursor(&mut tx, &turn.chat, seq).await?;
            if finished {
                sqlx::query("UPDATE tracks SET finished = 1 WHERE chat = ?1 AND turn = ?2")
                    .bind(&turn.chat).bind(&turn.turn).execute(&mut *tx).await.map_err(text)?;
                sqlx::query("UPDATE approvals SET params = NULL WHERE chat = ?1 AND turn = ?2")
                    .bind(&turn.chat).bind(&turn.turn).execute(&mut *tx).await.map_err(text)?;
            }
            tx.commit().await.map_err(text)
        })
    }

    pub fn open_request(
        &mut self, track: &Track, seq: u64, approval: &str, method: &str, request: &Value,
    ) -> Result<Option<Value>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let (id, method, params): (i64, String, Option<String>) = block_on(async {
            let mut tx = db.begin().await.map_err(text)?;
            sqlx::query(
                "INSERT INTO approvals (chat,turn,approval,method,params) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(chat,turn,approval) DO NOTHING",
            )
            .bind(&track.chat).bind(&track.turn).bind(approval).bind(method).bind(request.to_string())
            .execute(&mut *tx).await.map_err(text)?;
            let row = sqlx::query_as("SELECT id,method,params FROM approvals WHERE chat = ?1 AND turn = ?2 AND approval = ?3")
                .bind(&track.chat).bind(&track.turn).bind(approval)
                .fetch_one(&mut *tx).await.map_err(text)?;
            advance_cursor(&mut tx, &track.chat, seq).await?;
            tx.commit().await.map_err(text)?;
            Ok::<_, String>(row)
        })?;
        params.map(|raw| serde_json::from_str(&raw).map(|params| sidecar_request(-id, &method, params)).map_err(text)).transpose()
    }

    pub fn pending_requests(&self) -> Result<Vec<Value>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let rows: Vec<(i64, String, String)> = block_on(
            sqlx::query_as("SELECT id,method,params FROM approvals WHERE params IS NOT NULL ORDER BY id").fetch_all(&mut *db),
        )
        .map_err(text)?;
        let mut frames = Vec::new();
        for (id, method, raw) in rows {
            let params: Value = serde_json::from_str(&raw).map_err(text)?;
            if method == "exitPlanMode" {
                frames.push(plan_state(field(&params, "sessionId")?, Some(field(&params["toolInput"], "plan")?)));
            }
            frames.push(sidecar_request(-id, &method, params));
        }
        Ok(frames)
    }

    pub fn close_request(&self, track: &Track, approval: &str) -> Result<(), String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(
            sqlx::query("UPDATE approvals SET params = NULL WHERE chat = ?1 AND turn = ?2 AND approval = ?3")
                .bind(&track.chat).bind(&track.turn).bind(approval)
                .execute(&mut *db),
        )
        .map_err(text)?;
        Ok(())
    }

    pub fn checkout_head(
        &self,
        repo: &str,
        path: &str,
        branch: &str,
        head: Option<&str>,
    ) -> Result<Option<String>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let paths: Vec<(String, String)> = block_on(
            sqlx::query_as(
                "SELECT json_extract(result, '$.path'), json_extract(result, '$.head') FROM commands
             WHERE kind = 'workspace' AND json_extract(result, '$.repo') = ?1
               AND json_extract(result, '$.branch') = ?2 AND (?3 IS NULL OR json_extract(result, '$.head') = ?3)",
            )
            .bind(repo).bind(branch).bind(head)
            .fetch_all(&mut *db),
        )
        .map_err(text)?;
        for (recorded, head) in paths {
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
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(sqlx::query_scalar::<_, i64>("SELECT delivered FROM cursors WHERE chat = ?1").bind(chat).fetch_optional(&mut *db))
            .map(|seq| seq.unwrap_or(0) as u64)
            .map_err(text)
    }

    pub fn acknowledge(&mut self, chat: &str, seq: u64) -> Result<(), String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(advance_cursor(db, chat, seq))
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

async fn advance_cursor(db: &mut SqliteConnection, chat: &str, seq: u64) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO cursors (chat, delivered) VALUES (?1, ?2)
         ON CONFLICT(chat) DO UPDATE SET delivered = MAX(delivered, excluded.delivered)",
    )
    .bind(chat)
    .bind(seq as i64)
    .execute(db)
    .await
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
        let mut guard = self.conn();
        let db = &mut *guard;
        let recorded = block_on(async {
            let inserted = sqlx::query("INSERT INTO commands (kind, id, request) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING")
                .bind(key).bind(id).bind(fingerprint.as_slice())
                .execute(&mut *db).await.map_err(text)?.rows_affected();
            if inserted == 1 {
                return Ok::<_, String>(None);
            }
            let row: (Vec<u8>, Option<String>) = sqlx::query_as("SELECT request, result FROM commands WHERE kind = ?1 AND id = ?2")
                .bind(key).bind(id)
                .fetch_one(&mut *db).await.map_err(text)?;
            Ok(Some(row))
        })?;
        let Some((recorded, result)) = recorded else {
            return Ok(Claim::Acquired);
        };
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
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(async {
            let mut tx = db.begin().await.map_err(text)?;
            let changed = sqlx::query("UPDATE commands SET result = ?3 WHERE kind = ?1 AND id = ?2 AND result IS NULL")
                .bind(name(kind)).bind(id).bind(result.to_string())
                .execute(&mut *tx).await.map_err(text)?.rows_affected();
            if changed != 1 {
                return Err("Conductor command is not pending".into());
            }
            if kind == Write::Turn {
                let chat = field(context, "chat")?;
                let user_message = field(context, "user_message")?;
                let thread = field(result, "thread")?;
                let rca_turn = field(result, "turn")?;
                sqlx::query("INSERT INTO tracks (chat, turn, user_message, thread, rca_turn) VALUES (?1, ?2, ?3, ?4, ?5)")
                    .bind(chat).bind(id).bind(user_message).bind(thread).bind(rca_turn)
                    .execute(&mut *tx).await.map_err(text)?;
                let config = &context["config"];
                if config.is_object() {
                    sqlx::query("INSERT INTO turn_configs (turn, config) VALUES (?1, ?2)")
                        .bind(id).bind(json!({"config":config,"providerEvents":true}).to_string())
                        .execute(&mut *tx).await.map_err(text)?;
                }
            }
            if matches!(kind, Write::ApprovalReply | Write::InputReply) {
                let id = id.parse::<i64>().map_err(text)?;
                sqlx::query("UPDATE approvals SET params = NULL WHERE id = -?1").bind(id).execute(&mut *tx).await.map_err(text)?;
            }
            tx.commit().await.map_err(text)
        })
    }

    fn result(&self, kind: Write, id: &str) -> Result<Option<Value>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let result: Option<Option<String>> = block_on(
            sqlx::query_scalar("SELECT result FROM commands WHERE kind = ?1 AND id = ?2").bind(name(kind)).bind(id).fetch_optional(&mut *db),
        )
        .map_err(text)?;
        result
            .flatten()
            .map(|raw| serde_json::from_str(&raw).map_err(text))
            .transpose()
    }

    fn request_target(&self, id: i64) -> Result<Option<RequestTarget>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let row = block_on(
            sqlx::query(
                "SELECT tracks.thread, approvals.approval, approvals.params IS NOT NULL AND tracks.finished = 0,
                    approvals.method = 'askUserQuestion', json_array_length(approvals.params, '$.questions'),
                    approvals.method = 'exitPlanMode'
             FROM approvals JOIN tracks ON tracks.chat = approvals.chat AND tracks.turn = approvals.turn
             WHERE approvals.id = -?1",
            )
            .bind(id)
            .fetch_optional(&mut *db),
        )
        .map_err(text)?;
        row.map(|row| {
            Ok(RequestTarget {
                thread: row.try_get(0).map_err(text)?,
                request: row.try_get(1).map_err(text)?,
                pending: row.try_get(2).map_err(text)?,
                question: row.try_get(3).map_err(text)?,
                question_count: row.try_get::<Option<i64>, _>(4).map_err(text)?.map(|count| count as usize),
                plan: row.try_get(5).map_err(text)?,
            })
        })
        .transpose()
    }

    fn active_turn(&self, chat: &str, thread: &str) -> Result<Option<String>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        block_on(
            sqlx::query_scalar("SELECT rca_turn FROM tracks WHERE chat = ?1 AND thread = ?2 AND finished = 0").bind(chat).bind(thread).fetch_optional(&mut *db),
        )
        .map_err(text)
    }

    fn history_identities(&self, chat: &str) -> Result<HashMap<String, HistoryIdentity>, String> {
        let mut guard = self.conn();
        let db = &mut *guard;
        let rows: Vec<(String, String, String, Option<String>)> = block_on(
            sqlx::query_as(
                "SELECT tracks.rca_turn, tracks.turn, tracks.user_message, turn_configs.config
                      FROM tracks LEFT JOIN turn_configs ON tracks.turn = turn_configs.turn WHERE tracks.chat = ?1",
            )
            .bind(chat)
            .fetch_all(&mut *db),
        )
        .map_err(text)?;
        rows.into_iter()
            .map(|(rca_turn, turn, user_message, raw)| {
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
