use std::collections::{BTreeMap, BTreeSet};

use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait};

use super::entities::{ci_screen, ci_use_case};
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports::traces::{TracesReader, TracesWriter};
use crate::domain::traces::{CiScreenTiming, CiUseCase};

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

const CHUNK: usize = 150;

fn use_case_model(r: &CiUseCase) -> ci_use_case::ActiveModel {
    ci_use_case::ActiveModel {
        run_id: Set(r.run_id.clone()),
        job: Set(r.job.clone()),
        service: Set(r.service.clone()),
        use_case: Set(r.use_case.clone()),
        ts: Set(r.ts),
        calls: Set(r.calls),
        failed: Set(r.failed),
        cancelled: Set(r.cancelled),
        io: Set(serde_json::json!(r.io).to_string()),
        own_ms: Set(r.own_ms),
        total_ms: Set(r.total_ms),
    }
}

fn screen_model(r: &CiScreenTiming) -> ci_screen::ActiveModel {
    ci_screen::ActiveModel {
        run_id: Set(r.run_id.clone()),
        job: Set(r.job.clone()),
        platform: Set(r.platform.clone()),
        screen: Set(r.screen.clone()),
        timing: Set(r.timing.clone()),
        ts: Set(r.ts),
        samples_ms: Set(serde_json::json!(r.samples_ms).to_string()),
    }
}

fn parsed<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, StoreError> {
    serde_json::from_str(text).map_err(|e| StoreError::Backend(e.to_string()))
}

fn use_case(m: ci_use_case::Model) -> Result<CiUseCase, StoreError> {
    Ok(CiUseCase {
        io: parsed(&m.io)?,
        run_id: m.run_id,
        job: m.job,
        service: m.service,
        use_case: m.use_case,
        ts: m.ts,
        calls: m.calls,
        failed: m.failed,
        cancelled: m.cancelled,
        own_ms: m.own_ms,
        total_ms: m.total_ms,
    })
}

fn screen(m: ci_screen::Model) -> Result<CiScreenTiming, StoreError> {
    Ok(CiScreenTiming { samples_ms: parsed(&m.samples_ms)?, run_id: m.run_id, job: m.job, platform: m.platform, screen: m.screen, timing: m.timing, ts: m.ts })
}

#[async_trait::async_trait]
impl TracesWriter for SqliteCiStore {
    async fn record_traces(&self, use_cases: &[CiUseCase], screens: &[CiScreenTiming]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        let jobs: BTreeSet<(&str, &str)> = use_cases.iter().map(|r| (r.run_id.as_str(), r.job.as_str())).chain(screens.iter().map(|r| (r.run_id.as_str(), r.job.as_str()))).collect();
        for (run, job) in jobs {
            ci_use_case::Entity::delete_many().filter(ci_use_case::Column::RunId.eq(run)).filter(ci_use_case::Column::Job.eq(job)).exec(&tx).await.map_err(backend)?;
            ci_screen::Entity::delete_many().filter(ci_screen::Column::RunId.eq(run)).filter(ci_screen::Column::Job.eq(job)).exec(&tx).await.map_err(backend)?;
        }
        for chunk in use_cases.chunks(CHUNK) {
            ci_use_case::Entity::insert_many(chunk.iter().map(use_case_model)).exec_without_returning(&tx).await.map_err(backend)?;
        }
        for chunk in screens.chunks(CHUNK) {
            ci_screen::Entity::insert_many(chunk.iter().map(screen_model)).exec_without_returning(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl TracesReader for SqliteCiStore {
    async fn newest_traces(&self, runs: usize) -> Result<(Vec<CiUseCase>, Vec<CiScreenTiming>), StoreError> {
        let of_use_cases: Vec<(String, i64)> = ci_use_case::Entity::find().select_only().column(ci_use_case::Column::RunId).column(ci_use_case::Column::Ts).distinct().into_tuple().all(&self.db).await.map_err(backend)?;
        let of_screens: Vec<(String, i64)> = ci_screen::Entity::find().select_only().column(ci_screen::Column::RunId).column(ci_screen::Column::Ts).distinct().into_tuple().all(&self.db).await.map_err(backend)?;
        let mut newest = BTreeMap::<String, i64>::new();
        for (run, ts) in of_use_cases.into_iter().chain(of_screens) {
            let seen = newest.entry(run).or_insert(ts);
            *seen = ts.max(*seen);
        }
        let mut ids: Vec<(String, i64)> = newest.into_iter().collect();
        ids.sort_by(|a, b| (b.1, &b.0).cmp(&(a.1, &a.0)));
        let ids: Vec<String> = ids.into_iter().take(runs).map(|(run, _)| run).collect();
        let use_cases = ci_use_case::Entity::find().filter(ci_use_case::Column::RunId.is_in(ids.clone())).order_by_asc(ci_use_case::Column::RunId).all(&self.db).await.map_err(backend)?;
        let screens = ci_screen::Entity::find().filter(ci_screen::Column::RunId.is_in(ids)).order_by_asc(ci_screen::Column::RunId).all(&self.db).await.map_err(backend)?;
        Ok((use_cases.into_iter().map(use_case).collect::<Result<_, _>>()?, screens.into_iter().map(screen).collect::<Result<_, _>>()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(run: &str, ts: i64, calls: i64) -> CiUseCase {
        CiUseCase { run_id: run.into(), job: "browser 1/6".into(), service: "rca-service".into(), use_case: "Ask".into(), ts, calls, failed: 1, cancelled: 0, io: BTreeMap::from([("http".to_string(), 3)]), own_ms: 1.5, total_ms: 9.25 }
    }

    fn shown(run: &str, ts: i64) -> CiScreenTiming {
        CiScreenTiming { run_id: run.into(), job: "browser 1/6".into(), platform: "web".into(), screen: "leetcode/library".into(), timing: "fcp".into(), ts, samples_ms: vec![12.5, 40.0] }
    }

    #[tokio::test]
    async fn given_three_runs_with_traces_when_the_newest_two_are_read_then_their_rows_return_whole() {
        // Given one run with use cases and screens, a newer one with screens only, and an old one
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_traces(&[asked("2", 20, 4), asked("1", 10, 2)], &[shown("2", 20), shown("3", 30)]).await.unwrap();

        // When the newest two are read
        let read = store.newest_traces(2).await.unwrap();

        // Then the old one is not among them
        assert_eq!(read, (vec![asked("2", 20, 4)], vec![shown("2", 20), shown("3", 30)]));
    }

    #[tokio::test]
    async fn given_a_job_that_recorded_its_traces_when_it_records_them_again_then_the_second_rows_replace_the_first() {
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_traces(&[asked("1", 10, 2)], &[]).await.unwrap();

        store.record_traces(&[asked("1", 11, 5)], &[]).await.unwrap();

        assert_eq!(store.newest_traces(9).await.unwrap().0, [asked("1", 11, 5)]);
    }
}
