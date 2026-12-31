//! SQLite for the event log (one global sequence by AUTOINCREMENT), command receipts, and the hashed auth records. WAL and a busy
//! timeout let `wf t3 pair` write a grant while `wf t3 serve` runs on the same file.
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqliteRow, SqliteSynchronous};
use sqlx::{ConnectOptions, Connection, Row};
use serde_json::Value;
use std::future::Future;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use t3_core::ports::{AuthStore, EventDraft, EventStore, GrantRecord, GrantRefusal, MetaStore, Millis, Receipt, StorageProbe, StorageSample, StoreError, StoreResult, StoredEvent, TicketRecord, TokenRecord};

pub struct SqliteStore(Mutex<SqliteConnection>);

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS events (sequence INTEGER PRIMARY KEY AUTOINCREMENT, event_id TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL, thread_id TEXT, project_id TEXT, occurred_at INTEGER NOT NULL, payload TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS events_thread ON events (thread_id, sequence);
CREATE TABLE IF NOT EXISTS receipts (command_id TEXT PRIMARY KEY, command_type TEXT NOT NULL, sequence INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS grants (hash TEXT PRIMARY KEY, scopes TEXT NOT NULL, label TEXT NOT NULL, expires_at INTEGER NOT NULL, used_at INTEGER);
CREATE TABLE IF NOT EXISTS tokens (hash TEXT PRIMARY KEY, id TEXT NOT NULL, scopes TEXT NOT NULL, label TEXT NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS tickets (hash TEXT PRIMARY KEY, token_id TEXT NOT NULL, scopes TEXT NOT NULL, use TEXT NOT NULL, expires_at INTEGER NOT NULL, used_at INTEGER);
";

fn err(e: impl std::fmt::Display) -> StoreError {
    StoreError(e.to_string())
}

fn scopes_text(scopes: &[String]) -> String {
    Value::from(scopes.to_vec()).to_string()
}

fn scopes_of(text: &str) -> Vec<String> {
    serde_json::from_str(text).unwrap_or_default()
}

/// The ports are synchronous and called from async threads too: the query runs on a shared runtime driven from a scoped thread,
/// since `block_on` panics inside another runtime.
fn block_on<T: Send, E: Send>(future: impl Future<Output = Result<T, E>> + Send) -> Result<T, E> {
    let span = tracing::info_span!("db", otel.name = "db.threads.query", otel.kind = "client", db.store = "threads", db.operation = "query", otel.status_code = tracing::field::Empty).entered();
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("sqlite runtime"));
    let result = std::thread::scope(|scope| scope.spawn(|| runtime.block_on(future)).join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
    if result.is_err() {
        span.record("otel.status_code", "ERROR");
    }
    result
}

impl SqliteStore {
    /// Opens (creating, mode 0600) the database at `path`.
    pub fn open(path: &Path) -> StoreResult<SqliteStore> {
        let fresh = !path.exists();
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .busy_timeout(std::time::Duration::from_secs(5))
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .disable_statement_logging();
        let conn = block_on(async {
            let mut conn = options.connect().await?;
            sqlx::raw_sql(SCHEMA).execute(&mut conn).await?;
            // a database from before event ids: the column is added, old rows keep an empty id
            let _ = sqlx::query("ALTER TABLE events ADD COLUMN event_id TEXT NOT NULL DEFAULT ''").execute(&mut conn).await;
            Ok::<_, sqlx::Error>(conn)
        })
        .map_err(err)?;
        if fresh {
            #[cfg(unix)]
            std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).map_err(err)?;
        }
        Ok(SqliteStore(Mutex::new(conn)))
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, SqliteConnection> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn event_of(row: &SqliteRow) -> Result<StoredEvent, sqlx::Error> {
    let payload: String = row.try_get(6)?;
    Ok(StoredEvent { sequence: row.try_get::<i64, _>(0)? as u64, event_id: row.try_get(1)?, kind: row.try_get(2)?, thread_id: row.try_get(3)?, project_id: row.try_get(4)?, occurred_at: row.try_get(5)?, payload: serde_json::from_str(&payload).unwrap_or(Value::Null) })
}

impl EventStore for SqliteStore {
    fn append(&self, drafts: Vec<EventDraft>, receipt: Option<(&str, &str)>) -> StoreResult<Vec<StoredEvent>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(async {
            let mut tx = conn.begin().await?;
            let mut out = Vec::new();
            for d in drafts {
                let done = sqlx::query("INSERT INTO events (event_id, kind, thread_id, project_id, occurred_at, payload) VALUES (?6, ?1, ?2, ?3, ?4, ?5)").bind(&d.kind).bind(&d.thread_id).bind(&d.project_id).bind(d.occurred_at).bind(d.payload.to_string()).bind(&d.event_id).execute(&mut *tx).await?;
                out.push(StoredEvent { sequence: done.last_insert_rowid() as u64, event_id: d.event_id, kind: d.kind, thread_id: d.thread_id, project_id: d.project_id, occurred_at: d.occurred_at, payload: d.payload });
            }
            if let (Some((id, kind)), Some(last)) = (receipt, out.last()) {
                sqlx::query("INSERT OR IGNORE INTO receipts (command_id, command_type, sequence) VALUES (?1, ?2, ?3)").bind(id).bind(kind).bind(last.sequence as i64).execute(&mut *tx).await?;
            }
            tx.commit().await?;
            Ok::<_, sqlx::Error>(out)
        })
        .map_err(err)
    }

    fn read_after(&self, after: u64) -> StoreResult<Vec<StoredEvent>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(async {
            let rows = sqlx::query("SELECT sequence, event_id, kind, thread_id, project_id, occurred_at, payload FROM events WHERE sequence > ?1 ORDER BY sequence").bind(after as i64).fetch_all(&mut *conn).await?;
            rows.iter().map(event_of).collect::<Result<Vec<_>, _>>()
        })
        .map_err(err)
    }

    fn last_sequence(&self) -> StoreResult<u64> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        let last: Option<i64> = block_on(sqlx::query_scalar("SELECT MAX(sequence) FROM events").fetch_one(&mut *conn)).map_err(err)?;
        Ok(last.unwrap_or(0) as u64)
    }

    fn receipt(&self, command_id: &str) -> StoreResult<Option<Receipt>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        let row = block_on(sqlx::query("SELECT command_type, sequence FROM receipts WHERE command_id = ?1").bind(command_id).fetch_optional(&mut *conn)).map_err(err)?;
        row.map(|r| Ok(Receipt { command_type: r.try_get(0).map_err(err)?, sequence: r.try_get::<i64, _>(1).map_err(err)? as u64 })).transpose()
    }
}

fn token_of(r: &SqliteRow) -> Result<TokenRecord, sqlx::Error> {
    Ok(TokenRecord { id: r.try_get(0)?, scopes: scopes_of(&r.try_get::<String, _>(1)?), label: r.try_get(2)?, expires_at: r.try_get(3)? })
}

impl AuthStore for SqliteStore {
    fn put_grant(&self, hash: &str, grant: &GrantRecord, expires_at: Millis) -> StoreResult<()> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(sqlx::query("INSERT INTO grants (hash, scopes, label, expires_at) VALUES (?1, ?2, ?3, ?4)").bind(hash).bind(scopes_text(&grant.scopes)).bind(&grant.label).bind(expires_at).execute(&mut *conn)).map_err(err)?;
        Ok(())
    }

    fn consume_grant(&self, hash: &str, now: Millis) -> StoreResult<Result<GrantRecord, GrantRefusal>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        let (claimed, row) = block_on(async {
            let claimed = sqlx::query("UPDATE grants SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL AND expires_at > ?2").bind(hash).bind(now).execute(&mut *conn).await?.rows_affected();
            let row = sqlx::query("SELECT scopes, label, used_at FROM grants WHERE hash = ?1").bind(hash).fetch_optional(&mut *conn).await?;
            let row = row.map(|r| Ok::<_, sqlx::Error>((r.try_get::<String, _>(0)?, r.try_get::<String, _>(1)?, r.try_get::<Option<i64>, _>(2)?))).transpose()?;
            Ok::<_, sqlx::Error>((claimed, row))
        })
        .map_err(err)?;
        Ok(match (claimed, row) {
            (_, None) => Err(GrantRefusal::Unknown),
            (1, Some((scopes, label, _))) => Ok(GrantRecord { scopes: scopes_of(&scopes), label }),
            (_, Some((_, _, Some(_)))) => Err(GrantRefusal::Used),
            (_, Some(_)) => Err(GrantRefusal::Expired),
        })
    }

    fn put_token(&self, hash: &str, token: &TokenRecord) -> StoreResult<()> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(sqlx::query("INSERT INTO tokens (hash, id, scopes, label, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)").bind(hash).bind(&token.id).bind(scopes_text(&token.scopes)).bind(&token.label).bind(token.expires_at).execute(&mut *conn)).map_err(err)?;
        Ok(())
    }

    fn find_token(&self, hash: &str) -> StoreResult<Option<TokenRecord>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        let row = block_on(sqlx::query("SELECT id, scopes, label, expires_at FROM tokens WHERE hash = ?1").bind(hash).fetch_optional(&mut *conn)).map_err(err)?;
        row.as_ref().map(token_of).transpose().map_err(err)
    }

    fn put_ticket(&self, hash: &str, ticket: &TicketRecord, expires_at: Millis) -> StoreResult<()> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(sqlx::query("INSERT INTO tickets (hash, token_id, scopes, use, expires_at) VALUES (?1, ?2, ?3, ?4, ?5)").bind(hash).bind(&ticket.token_id).bind(scopes_text(&ticket.scopes)).bind(&ticket.use_).bind(expires_at).execute(&mut *conn)).map_err(err)?;
        Ok(())
    }

    fn consume_ticket(&self, hash: &str, now: Millis) -> StoreResult<Option<TicketRecord>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(async {
            let claimed = sqlx::query("UPDATE tickets SET used_at = ?2 WHERE hash = ?1 AND used_at IS NULL AND expires_at > ?2").bind(hash).bind(now).execute(&mut *conn).await?.rows_affected();
            if claimed != 1 {
                return Ok(None);
            }
            let row = sqlx::query("SELECT token_id, scopes, use FROM tickets WHERE hash = ?1").bind(hash).fetch_optional(&mut *conn).await?;
            row.map(|r| Ok(TicketRecord { token_id: r.try_get(0)?, scopes: scopes_of(&r.try_get::<String, _>(1)?), use_: r.try_get(2)? })).transpose()
        })
        .map_err(|e: sqlx::Error| err(e))
    }

    fn revoke_token(&self, id: &str) -> StoreResult<bool> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(async {
            sqlx::query("DELETE FROM tickets WHERE token_id = ?1").bind(id).execute(&mut *conn).await?;
            Ok::<_, sqlx::Error>(sqlx::query("DELETE FROM tokens WHERE id = ?1").bind(id).execute(&mut *conn).await?.rows_affected() > 0)
        })
        .map_err(err)
    }

    fn revoke_other_tokens(&self, keep_id: &str, now: Millis) -> StoreResult<usize> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(async {
            sqlx::query("DELETE FROM tickets WHERE token_id != ?1").bind(keep_id).execute(&mut *conn).await?;
            // The expired ones go too, but a count of what was live is what the caller reads
            sqlx::query("DELETE FROM tokens WHERE id != ?1 AND expires_at <= ?2").bind(keep_id).bind(now).execute(&mut *conn).await?;
            Ok::<_, sqlx::Error>(sqlx::query("DELETE FROM tokens WHERE id != ?1").bind(keep_id).execute(&mut *conn).await?.rows_affected() as usize)
        })
        .map_err(err)
    }

    fn revoke_grant(&self, id: &str) -> StoreResult<bool> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        Ok(block_on(sqlx::query("DELETE FROM grants WHERE substr(hash, 1, length(?1)) = ?1 AND used_at IS NULL").bind(id).execute(&mut *conn)).map_err(err)?.rows_affected() > 0)
    }

    fn list_tokens(&self, now: Millis) -> StoreResult<Vec<TokenRecord>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        let rows = block_on(sqlx::query("SELECT id, scopes, label, expires_at FROM tokens WHERE expires_at > ?1 ORDER BY expires_at, id").bind(now).fetch_all(&mut *conn)).map_err(err)?;
        rows.iter().map(token_of).collect::<Result<_, _>>().map_err(err)
    }

    fn list_grants(&self, now: Millis) -> StoreResult<Vec<(String, GrantRecord, Millis)>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        let rows = block_on(sqlx::query("SELECT hash, scopes, label, expires_at FROM grants WHERE used_at IS NULL AND expires_at > ?1 ORDER BY expires_at, hash").bind(now).fetch_all(&mut *conn)).map_err(err)?;
        rows.iter().map(|r| Ok((r.try_get::<String, _>(0)?, GrantRecord { scopes: scopes_of(&r.try_get::<String, _>(1)?), label: r.try_get(2)? }, r.try_get::<i64, _>(3)?))).collect::<Result<_, sqlx::Error>>().map_err(err)
    }
}

impl MetaStore for SqliteStore {
    fn get(&self, key: &str) -> StoreResult<Option<String>> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(sqlx::query_scalar("SELECT value FROM meta WHERE key = ?1").bind(key).fetch_optional(&mut *conn)).map_err(err)
    }

    fn set(&self, key: &str, value: &str) -> StoreResult<()> {
        let mut guard = self.conn();
        let conn = &mut *guard;
        block_on(sqlx::query("INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value").bind(key).bind(value).execute(&mut *conn)).map_err(err)?;
        Ok(())
    }
}

impl StorageProbe for SqliteStore {
    fn sample(&self) -> Result<StorageSample, String> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let conn = &mut *guard;
        block_on(async {
            let page: i64 = sqlx::query_scalar("PRAGMA page_size").fetch_one(&mut *conn).await?;
            let count: i64 = sqlx::query_scalar("PRAGMA page_count").fetch_one(&mut *conn).await?;
            let free: i64 = sqlx::query_scalar("PRAGMA freelist_count").fetch_one(&mut *conn).await?;
            let vacuum: i64 = sqlx::query_scalar("PRAGMA auto_vacuum").fetch_one(&mut *conn).await?;
            let path: String = sqlx::query_scalar("SELECT file FROM pragma_database_list WHERE name = 'main'").fetch_one(&mut *conn).await?;
            let page = page.max(0) as u64;
            Ok::<_, sqlx::Error>(StorageSample { database_bytes: count.max(0) as u64 * page, reclaimable_bytes: free.max(0) as u64 * page, incremental_vacuum: vacuum.max(0) == 2, path })
        })
        .map_err(|e| e.to_string())
    }
}
