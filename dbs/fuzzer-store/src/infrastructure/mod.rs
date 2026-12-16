mod migrations;

use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement,
    TransactionTrait, Value,
};
use sea_orm_migration::MigratorTrait;
use std::time::Duration;

use crate::application::{validate_document, FuzzerStore};
use crate::domain::{
    CrawlDisposition, CrawlDocument, CrawlPath, CrawlRun, CrawlStep, ScreenshotArchive,
    ScreenshotMember, ScreenshotReference,
};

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
    async fn save_dispositions(&self, dispositions: &[CrawlDisposition]) -> Result<(), String> {
        let db = self.db.begin().await.map_err(backend)?;
        for disposition in dispositions {
            if !disposition
                .evidence
                .as_object()
                .is_some_and(|evidence| !evidence.is_empty())
            {
                return Err("A frontier disposition requires evidence".into());
            }
            let evidence =
                serde_json::to_string(&disposition.evidence).map_err(|error| error.to_string())?;
            let edited = db.execute_raw(sql(
                "INSERT INTO frontier_dispositions (crawl, screen, action, observation, reason, evidence)
                 SELECT i.crawl, i.screen, i.action, s.observation, ?, ?
                 FROM interactions i JOIN snapshots s ON s.crawl=i.crawl AND s.fingerprint=i.screen
                 WHERE i.crawl=? AND i.screen=? AND i.action=? AND s.observation=?
                 ON CONFLICT(crawl, screen, action, observation) DO UPDATE SET
                    reason=excluded.reason, evidence=excluded.evidence",
                [
                    disposition.reason.as_str().into(),
                    evidence.as_str().into(),
                    disposition.crawl.as_str().into(),
                    disposition.screen.as_str().into(),
                    disposition.action.as_str().into(),
                    disposition.observation.as_str().into(),
                ],
            )).await.map_err(backend)?;
            if edited.rows_affected() != 1 {
                return Err(format!(
                    "Disposition does not match the saved observation for {} on {}",
                    disposition.action, disposition.screen
                ));
            }
        }
        db.commit().await.map_err(backend)
    }

    async fn dispositions(&self, crawl: &str) -> Result<Vec<CrawlDisposition>, String> {
        self.db.query_all_raw(sql(
            "SELECT d.screen, d.action, d.observation, d.reason, d.evidence
             FROM frontier_dispositions d
             JOIN snapshots s ON s.crawl=d.crawl AND s.fingerprint=d.screen AND s.observation=d.observation
             JOIN interactions i ON i.crawl=d.crawl AND i.screen=d.screen AND i.action=d.action
             WHERE d.crawl=? AND i.status='pending' ORDER BY d.screen, d.action",
            [crawl.into()],
        )).await.map_err(backend)?.into_iter().map(|row| {
            let evidence: String = row.try_get_by_index(4).map_err(backend)?;
            Ok(CrawlDisposition {
                crawl: crawl.into(),
                screen: row.try_get_by_index(0).map_err(backend)?,
                action: row.try_get_by_index(1).map_err(backend)?,
                observation: row.try_get_by_index(2).map_err(backend)?,
                reason: row.try_get_by_index(3).map_err(backend)?,
                evidence: serde_json::from_str(&evidence).map_err(|error| error.to_string())?,
            })
        }).collect()
    }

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
                for snapshot in &document.snapshots {
                    if let Some(hash) = &snapshot.screenshot_sha256 {
                        exec(&db, "UPDATE snapshots SET screenshot_sha256=?
                            WHERE crawl=? AND fingerprint=? AND screenshot=? AND screenshot_sha256 IS NULL",
                            [hash.as_str().into(), crawl.into(), snapshot.fingerprint.as_str().into(),
                             snapshot.screenshot.as_deref().into()]).await?;
                    }
                }
                db.commit().await.map_err(backend)?;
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
            exec(&db, "INSERT INTO snapshots VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(crawl, fingerprint) DO UPDATE SET
                identity=excluded.identity, observation=excluded.observation, screenshot=COALESCE(excluded.screenshot, snapshots.screenshot),
                screenshot_sha256=COALESCE(excluded.screenshot_sha256, snapshots.screenshot_sha256)",
                 [crawl.into(), snapshot.fingerprint.as_str().into(), snapshot.identity.as_str().into(),
                  snapshot.observation.as_deref().into(), snapshot.screenshot.as_deref().into(), snapshot.screenshot_sha256.as_deref().into()]).await?;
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
        if !document.paths.is_empty() {
            let paths =
                serde_json::to_string(&document.paths).map_err(|error| error.to_string())?;
            exec(
                &db,
                "INSERT OR IGNORE INTO paths (crawl, id, kind, name, destination, completion)
                 SELECT ?, path.value ->> '$.id', path.value ->> '$.kind', path.value ->> '$.name',
                        path.value ->> '$.destination', path.value ->> '$.completion'
                 FROM json_each(?) AS path",
                [crawl.into(), paths.as_str().into()],
            )
            .await?;
            exec(
                &db,
                "INSERT OR IGNORE INTO path_steps (crawl, path, position, source, action, destination)
                 SELECT ?, path.value ->> '$.id', step.key, step.value ->> '$.source',
                        step.value ->> '$.action', step.value ->> '$.destination'
                 FROM json_each(?) AS path, json_each(path.value, '$.steps') AS step",
                [crawl.into(), paths.as_str().into()],
            )
            .await?;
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

    async fn archive(&self, archive: &ScreenshotArchive) -> Result<(), String> {
        let db = self.db.begin().await.map_err(backend)?;
        let key = archive.id.as_str();
        let existing = db
            .query_one_raw(sql(
                "SELECT archive_sha256 FROM screenshot_archives WHERE id=?",
                [key.into()],
            ))
            .await
            .map_err(backend)?;
        if let Some(row) = existing {
            let hash: String = row.try_get_by_index(0).map_err(backend)?;
            if hash != archive.sha256 {
                return Err("The artifact ID already refers to another verified archive".into());
            }
        }
        exec(
            &db,
            "INSERT OR IGNORE INTO screenshot_archives VALUES (?, ?, ?)",
            [
                key.into(),
                archive.sha256.as_str().into(),
                i64::from(archive.bytes).into(),
            ],
        )
        .await?;
        if let Some(run) = &archive.run {
            exec(
                &db,
                "INSERT OR IGNORE INTO screenshot_archive_runs VALUES (?, ?)",
                [key.into(), run.as_str().into()],
            )
            .await?;
        }
        for image in &archive.images {
            exec(
                &db,
                "INSERT OR IGNORE INTO screenshot_members VALUES (?, ?, ?, ?, ?, ?, ?)",
                [
                    key.into(),
                    image.source.as_str().into(),
                    image.member.as_str().into(),
                    i64::from(image.width).into(),
                    i64::from(image.height).into(),
                    image.sha256.as_str().into(),
                    image.source_sha256.as_str().into(),
                ],
            )
            .await?;
        }
        db.commit().await.map_err(backend)
    }

    async fn image(
        &self,
        crawl: &str,
        fingerprint: &str,
    ) -> Result<Option<ScreenshotReference>, String> {
        let row = self.db.query_one_raw(sql(
            "SELECT a.id, a.archive_sha256, m.source, m.member, m.width, m.height, m.sha256, m.source_sha256
             FROM snapshots s JOIN screenshot_members m ON s.screenshot=m.source
             JOIN screenshot_archives a ON a.id=m.archive
             WHERE s.crawl=? AND s.fingerprint=? AND (s.screenshot_sha256=m.source_sha256 OR (
                s.screenshot_sha256 IS NULL AND (SELECT COUNT(DISTINCT candidate.source_sha256)
                    FROM screenshot_members candidate WHERE candidate.source=s.screenshot)=1
             )) ORDER BY a.id DESC LIMIT 1",
             [crawl.into(), fingerprint.into()],
        )).await.map_err(backend)?;
        row.map(|record| {
            Ok(ScreenshotReference {
                artifact: record.try_get("", "id").map_err(backend)?,
                archive_sha256: record.try_get("", "archive_sha256").map_err(backend)?,
                image: ScreenshotMember {
                    source: record.try_get("", "source").map_err(backend)?,
                    member: record.try_get("", "member").map_err(backend)?,
                    width: record.try_get("", "width").map_err(backend)?,
                    height: record.try_get("", "height").map_err(backend)?,
                    sha256: record.try_get("", "sha256").map_err(backend)?,
                    source_sha256: record.try_get("", "source_sha256").map_err(backend)?,
                },
            })
        })
        .transpose()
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
