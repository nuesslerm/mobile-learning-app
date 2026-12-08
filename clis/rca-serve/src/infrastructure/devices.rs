use rca_mobile_core::{
    pairing::{CredentialStore, SecretSource},
    Failure, Result,
};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{ConnectOptions, Connection};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use uuid::Uuid;

pub struct SqlDevices(PathBuf);
pub struct OsSecrets;
impl SecretSource for OsSecrets {
    fn generate(&self) -> String {
        Uuid::new_v4().simple().to_string()
    }
}

fn hash(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}
fn store_error(error: sqlx::Error) -> Failure {
    Failure::new("STORE_ERROR", error.to_string())
}

/// The credential ports are synchronous and run on async threads: the query runs on a shared runtime driven from a scoped thread,
/// since `block_on` panics inside another runtime.
fn block_on<F: Future + Send>(future: F) -> F::Output
where
    F::Output: Send,
{
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("sqlite runtime"));
    std::thread::scope(|scope| scope.spawn(|| runtime.block_on(future)).join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
}

impl SqlDevices {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir).map_err(|e| Failure::new("STORE_ERROR", e.to_string()))?;
        let store = Self(dir.join("mobile.sqlite"));
        let mut db = store.db()?;
        block_on(sqlx::raw_sql("CREATE TABLE IF NOT EXISTS invites (hash TEXT PRIMARY KEY, expires INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS devices (hash TEXT PRIMARY KEY);").execute(&mut db)).map_err(store_error)?;
        Ok(store)
    }

    fn db(&self) -> Result<SqliteConnection> {
        let options = SqliteConnectOptions::new().filename(&self.0).create_if_missing(true).disable_statement_logging();
        block_on(options.connect()).map_err(store_error)
    }
}

impl CredentialStore for SqlDevices {
    fn save_invite(&self, code: &str, ttl: i64) -> Result<()> {
        let mut db = self.db()?;
        block_on(async {
            sqlx::query("DELETE FROM invites WHERE expires <= unixepoch()").execute(&mut db).await?;
            sqlx::query("INSERT INTO invites(hash,expires) VALUES(?1,unixepoch()+?2)").bind(hash(code)).bind(ttl).execute(&mut db).await?;
            Ok(())
        })
        .map_err(store_error)
    }
    fn redeem_once(&self, code: &str, token: &str) -> Result<bool> {
        let mut db = self.db()?;
        block_on(async {
            let mut transaction = db.begin_with("BEGIN IMMEDIATE").await?;
            let redeemed = sqlx::query("DELETE FROM invites WHERE hash=?1 AND expires>unixepoch()").bind(hash(code)).execute(&mut *transaction).await?.rows_affected();
            if redeemed == 0 {
                return Ok(false);
            }
            sqlx::query("INSERT INTO devices(hash) VALUES(?1)").bind(hash(token)).execute(&mut *transaction).await?;
            transaction.commit().await?;
            Ok(true)
        })
        .map_err(store_error)
    }

    fn authenticated(&self, token: &str) -> Result<bool> {
        let mut db = self.db()?;
        block_on(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM devices WHERE hash=?1)").bind(hash(token)).fetch_one(&mut db)).map_err(store_error)
    }

    fn revoke(&self, token: &str) -> Result<()> {
        let mut db = self.db()?;
        block_on(sqlx::query("DELETE FROM devices WHERE hash=?1").bind(hash(token)).execute(&mut db)).map_err(store_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::hash;

    #[test]
    fn given_a_token_when_hashed_then_it_is_the_sha256_hex_and_the_same_every_time() {
        assert_eq!(hash("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hash("abc"), hash("abc"));
        assert_ne!(hash("abc"), hash("abd"));
    }
}
