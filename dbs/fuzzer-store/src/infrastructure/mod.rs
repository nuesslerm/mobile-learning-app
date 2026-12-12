mod migrations;

use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement,
    TransactionTrait, Value,
};
use sea_orm_migration::MigratorTrait;
use std::time::Duration;

use crate::application::{validate_document, FuzzerStore};
use crate::domain::{CrawlDocument, CrawlPath, CrawlRun, CrawlStep};

pub struct SqliteFuzzerStore {
    db: DatabaseConnection,
}

impl SqliteFuzzerStore {
    pub async fn open(path: &std::path::Path) -> Result<Self, String> {
        let url = if path == std::path::Path::new(":memory:") {
            "sqlite::memory:".to_owned()
        } else {
            format!("sqlite://{}?mode=rwc", path.display())
        };
        let mut options = ConnectOptions::new(url);
        options.max_connections(1).map_sqlx_sqlite_opts(|options| {
            options
                .foreign_keys(true)
                .busy_timeout(Duration::from_secs(10))
        });
        let db = Database::connect(options).await.map_err(backend)?;
        migrations::Migrator::up(&db, None).await.map_err(backend)?;
        Ok(Self { db })
    }
}

fn backend(error: sea_orm::DbErr) -> String {
    error.to_string()
}

fn sql(query: &str, values: impl IntoIterator<Item = Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Sqlite, query, values)
}

async fn exec(
    db: &impl ConnectionTrait,
    query: &str,
    values: impl IntoIterator<Item = Value>,
) -> Result<(), String> {
    db.execute_raw(sql(query, values)).await.map_err(backend)?;
    Ok(())
}

#[async_trait::async_trait]
impl FuzzerStore for SqliteFuzzerStore {
    async fn graph(&self, crawl: &str) -> Result<Option<String>, String> {
        self.db
            .query_one_raw(sql("SELECT graph FROM crawls WHERE id = ?", [crawl.into()]))
            .await
            .map_err(backend)?
            .map(|row| row.try_get_by_index(0).map_err(backend))
            .transpose()
    }

    async fn save(&self, document: &CrawlDocument, import: Option<&str>) -> Result<bool, String> {
        validate_document(document)?;
        let db = self.db.begin().await.map_err(backend)?;
        let identity = &document.identity;
        let crawl = identity.id.as_str();
        if let Some(digest) = import {
            if db
                .query_one_raw(sql(
                    "SELECT 1 FROM imports WHERE digest = ?",
                    [digest.into()],
                ))
                .await
                .map_err(backend)?
                .is_some()
            {
                return Ok(false);
            }
        }
        exec(
            &db,
            "INSERT OR IGNORE INTO fixtures VALUES (?, ?)",
            [
                identity.fixture.as_str().into(),
                identity.platform.as_str().into(),
            ],
        )
        .await?;
        exec(
            &db,
            "INSERT OR IGNORE INTO builds VALUES (?)",
            [identity.build.as_str().into()],
        )
        .await?;
        exec(&db, "INSERT INTO crawls VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET start=excluded.start, graph=excluded.graph",
             [crawl.into(), identity.fixture.as_str().into(), identity.platform.as_str().into(), identity.build.as_str().into(),
              document.start.as_deref().into(), document.graph.as_str().into()]).await?;
        for observation in &document.observations {
            exec(
                &db,
                "INSERT OR IGNORE INTO observations VALUES (?, ?)",
                [
                    observation.digest.as_str().into(),
                    observation.hierarchy.as_str().into(),
                ],
            )
            .await?;
        }
        for snapshot in &document.snapshots {
            exec(&db, "INSERT INTO snapshots VALUES (?, ?, ?, ?, ?) ON CONFLICT(crawl, fingerprint) DO UPDATE SET identity=excluded.identity, observation=excluded.observation, screenshot=excluded.screenshot",
                 [crawl.into(), snapshot.fingerprint.as_str().into(), snapshot.identity.as_str().into(),
                  snapshot.observation.as_deref().into(), snapshot.screenshot.as_deref().into()]).await?;
        }
        for interaction in &document.interactions {
            exec(&db, "INSERT INTO interactions VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(crawl, screen, action) DO UPDATE SET definition=excluded.definition, status=excluded.status, reason=excluded.reason",
                 [crawl.into(), interaction.screen.as_str().into(), interaction.action.as_str().into(), interaction.definition.as_str().into(),
                  interaction.status.as_str().into(), interaction.reason.as_deref().into()]).await?;
        }
        for transition in &document.transitions {
            let step = &transition.step;
            exec(&db, "INSERT INTO transitions VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(crawl, source, action, destination) DO UPDATE SET evidence=excluded.evidence, before_screenshot=excluded.before_screenshot, after_screenshot=excluded.after_screenshot",
                 [crawl.into(), step.source.as_str().into(), step.action.as_str().into(), step.destination.as_str().into(),
                  transition.evidence.as_str().into(), transition.before_screenshot.as_deref().into(), transition.after_screenshot.as_deref().into()]).await?;
        }
        for path in &document.paths {
            exec(
                &db,
                "INSERT OR IGNORE INTO paths VALUES (?, ?, ?, ?, ?, ?)",
                [
                    crawl.into(),
                    path.id.as_str().into(),
                    path.kind.as_str().into(),
                    path.name.as_deref().into(),
                    path.destination.as_str().into(),
                    path.completion.as_deref().into(),
                ],
            )
            .await?;
            for (position, step) in path.steps.iter().enumerate() {
                exec(
                    &db,
                    "INSERT OR IGNORE INTO path_steps VALUES (?, ?, ?, ?, ?, ?)",
                    [
                        crawl.into(),
                        path.id.as_str().into(),
                        (position as i64).into(),
                        step.source.as_str().into(),
                        step.action.as_str().into(),
                        step.destination.as_str().into(),
                    ],
                )
                .await?;
            }
        }
        if let Some(digest) = import {
            exec(
                &db,
                "INSERT INTO imports VALUES (?, ?)",
                [digest.into(), crawl.into()],
            )
            .await?;
        }
        db.commit().await.map_err(backend)?;
        Ok(true)
    }

    async fn run(&self, crawl: &str, run: &CrawlRun) -> Result<(), String> {
        let db = self.db.begin().await.map_err(backend)?;
        exec(
            &db,
            "INSERT OR IGNORE INTO runs VALUES (?, ?, ?, ?, ?, ?)",
            [
                run.id.as_str().into(),
                crawl.into(),
                run.kind.as_str().into(),
                run.verdict.as_str().into(),
                run.duration_ms.map(i64::from).into(),
                run.report.as_str().into(),
            ],
        )
        .await?;
        for recording in &run.recordings {
            exec(&db, "INSERT INTO recordings VALUES (?, ?, ?) ON CONFLICT(run, file) DO UPDATE SET bundle=COALESCE(excluded.bundle, recordings.bundle)",
                 [run.id.as_str().into(), recording.file.as_str().into(), recording.bundle.as_deref().into()]).await?;
        }
        db.commit().await.map_err(backend)
    }

    async fn journey(&self, crawl: &str, name: &str) -> Result<Vec<CrawlPath>, String> {
        let records = self.db.query_all_raw(sql(
            "SELECT id, kind, name, destination, completion FROM paths WHERE crawl=? AND name=? AND kind='journey' ORDER BY id",
            [crawl.into(), name.into()],
        )).await.map_err(backend)?;
        let mut paths = Vec::new();
        for row in records {
            let id: String = row.try_get("", "id").map_err(backend)?;
            let steps = self.db.query_all_raw(sql(
                "SELECT source, action, destination FROM path_steps WHERE crawl=? AND path=? ORDER BY position",
                [crawl.into(), id.as_str().into()],
            )).await.map_err(backend)?;
            let steps = steps
                .into_iter()
                .map(|step| {
                    Ok(CrawlStep {
                        source: step.try_get("", "source").map_err(backend)?,
                        action: step.try_get("", "action").map_err(backend)?,
                        destination: step.try_get("", "destination").map_err(backend)?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            paths.push(CrawlPath {
                id,
                kind: row.try_get("", "kind").map_err(backend)?,
                name: row.try_get("", "name").map_err(backend)?,
                destination: row.try_get("", "destination").map_err(backend)?,
                completion: row.try_get("", "completion").map_err(backend)?,
                steps,
            });
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests;
