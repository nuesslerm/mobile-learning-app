use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, TransactionTrait};

use super::entities::{cache_budget, ci_cache_event, ci_command, ci_concurrency, ci_job, ci_metric, ci_plan, ci_plan_job, ci_plan_target, ci_run, ci_sample, ci_screen, ci_step, ci_task, ci_test, ci_test_step, ci_test_total, ci_unit, ci_use_case, health_report, test_result, wf_usage};
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports::budget::{CacheBudget, Retention, SAMPLE_RUNS};
use crate::domain::budget::CacheVerdict;

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

impl From<cache_budget::Model> for CacheVerdict {
    fn from(m: cache_budget::Model) -> Self {
        Self { provider: m.provider, over: m.over, observed_at: m.observed_at, observed_at_s: m.observed_at_s }
    }
}

#[async_trait::async_trait]
impl CacheBudget for SqliteCiStore {
    async fn publish_verdicts(&self, verdicts: &[CacheVerdict]) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        for v in verdicts {
            let row = cache_budget::ActiveModel { provider: Set(v.provider.clone()), over: Set(v.over), observed_at: Set(v.observed_at.clone()), observed_at_s: Set(v.observed_at_s) };
            cache_budget::Entity::insert(row)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(cache_budget::Column::Provider)
                        .update_columns([cache_budget::Column::Over, cache_budget::Column::ObservedAt, cache_budget::Column::ObservedAtS])
                        .to_owned(),
                )
                .exec(&tx)
                .await
                .map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }

    async fn verdicts(&self) -> Result<Vec<CacheVerdict>, StoreError> {
        Ok(cache_budget::Entity::find().all(&self.db).await.map_err(backend)?.into_iter().map(Into::into).collect())
    }
}

/// Deletes the rows of every run table whose run is not in `$keep`.
macro_rules! keep_runs {
    ($db:expr, $keep:expr, $($module:ident),+) => {
        $( $module::Entity::delete_many().filter($module::Column::RunId.is_not_in($keep.iter().cloned())).exec($db).await.map_err(backend)?; )+
    };
}

#[async_trait::async_trait]
impl Retention for SqliteCiStore {
    async fn prune(&self, days: i64) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        ci_command::Entity::delete_many().exec(&tx).await.map_err(backend)?;
        // jobs count seconds and tasks milliseconds
        let newest_job = ci_job::Entity::find().order_by_desc(ci_job::Column::Ts).one(&tx).await.map_err(backend)?.map(|j| j.ts);
        let newest_task = ci_task::Entity::find().order_by_desc(ci_task::Column::Ts).one(&tx).await.map_err(backend)?.map(|t| t.ts);
        let Some(newest) = [newest_job, newest_task.map(|ms| ms / 1000)].into_iter().flatten().max() else { return tx.commit().await.map_err(backend) };
        let cutoff = newest - days * 86_400;
        let mut keep: Vec<String> = ci_job::Entity::find().select_only().column(ci_job::Column::RunId).distinct().filter(ci_job::Column::Ts.gte(cutoff)).into_tuple().all(&tx).await.map_err(backend)?;
        keep.extend(ci_task::Entity::find().select_only().column(ci_task::Column::RunId).distinct().filter(ci_task::Column::Ts.gte(cutoff * 1000)).into_tuple::<String>().all(&tx).await.map_err(backend)?);
        keep.sort();
        keep.dedup();
        keep_runs!(&tx, keep, ci_run, ci_job, ci_step, ci_task, ci_unit, ci_test, ci_test_step, ci_test_total, ci_cache_event, ci_concurrency, ci_sample, ci_plan, ci_plan_job, ci_plan_target, ci_use_case, ci_screen);
        let job_runs = ci_job::Entity::find().select_only().column(ci_job::Column::RunId).into_query();
        let newest_runs = ci_job::Entity::find()
            .select_only()
            .column(ci_job::Column::RunId)
            .group_by(ci_job::Column::RunId)
            .order_by_desc(Expr::col(ci_job::Column::Ts).max())
            .order_by_desc(ci_job::Column::RunId)
            .limit(SAMPLE_RUNS)
            .into_query();
        ci_sample::Entity::delete_many().filter(ci_sample::Column::RunId.in_subquery(job_runs.clone())).filter(ci_sample::Column::RunId.not_in_subquery(newest_runs.clone())).exec(&tx).await.map_err(backend)?;
        ci_plan_target::Entity::delete_many().filter(ci_plan_target::Column::Decision.ne("run")).filter(ci_plan_target::Column::RunId.in_subquery(job_runs)).filter(ci_plan_target::Column::RunId.not_in_subquery(newest_runs)).exec(&tx).await.map_err(backend)?;
        let cutoff_ms = cutoff * 1000;
        ci_metric::Entity::delete_many().filter(ci_metric::Column::Ts.lt(cutoff_ms)).exec(&tx).await.map_err(backend)?;
        test_result::Entity::delete_many().filter(test_result::Column::Ts.lt(cutoff_ms)).exec(&tx).await.map_err(backend)?;
        wf_usage::Entity::delete_many().filter(wf_usage::Column::Ts.lt(cutoff_ms)).exec(&tx).await.map_err(backend)?;
        health_report::Entity::delete_many().filter(health_report::Column::Ts.lt(cutoff_ms)).exec(&tx).await.map_err(backend)?;
        tx.commit().await.map_err(backend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> SqliteCiStore {
        SqliteCiStore::connect("sqlite::memory:").await.unwrap()
    }

    #[tokio::test]
    async fn given_a_verdict_when_published_again_then_the_provider_keeps_one_row_with_the_new_value() {
        let store = store().await;
        let v = |over| CacheVerdict { provider: "r2".into(), over, observed_at: "t".into(), observed_at_s: 5 };
        store.publish_verdicts(&[v(false)]).await.unwrap();
        store.publish_verdicts(&[v(true)]).await.unwrap();
        assert_eq!(store.verdicts().await.unwrap(), vec![v(true)]);
    }

    #[tokio::test]
    async fn given_runs_on_both_sides_of_the_window_when_pruned_then_only_the_recent_runs_and_a_run_with_tasks_alone_stay() {
        let store = store().await;
        let day = 86_400;
        let job = |run: &str, ts: i64| ci_job::ActiveModel { run_id: Set(run.into()), area: Set(String::new()), job: Set("j".into()), sha: Set("a".into()), ts: Set(ts), kind: Set("k".into()), secs: Set(1), queued: Set(0), ..Default::default() };
        ci_job::Entity::insert_many([job("old", 1000), job("new", 1000 + 20 * day)]).exec(&store.db).await.unwrap();
        let task = ci_task::ActiveModel { run_id: Set("seeded".into()), area: Set(String::new()), task: Set("t".into()), hash: Set("h".into()), sha: Set("a".into()), ts: Set((1000 + 20 * day) * 1000), job: Set("j".into()), outcome: Set("ran".into()), ms: Set(1), passed: Set(1), ..Default::default() };
        ci_task::Entity::insert(task).exec(&store.db).await.unwrap();
        store.prune(14).await.unwrap();
        let mut runs: Vec<String> = ci_job::Entity::find().all(&store.db).await.unwrap().into_iter().map(|j| j.run_id).collect();
        runs.extend(ci_task::Entity::find().all(&store.db).await.unwrap().into_iter().map(|t| t.run_id));
        runs.sort();
        assert_eq!(runs, ["new", "seeded"]);
    }

    #[tokio::test]
    async fn given_more_sampled_runs_than_the_cap_when_pruned_then_only_the_newest_runs_by_job_and_a_run_of_tasks_alone_keep_their_samples() {
        use crate::application::ports::samples::SamplesWriter;
        use crate::domain::records::CiSample;
        let store = store().await;
        let (now, runs) = (1_800_000_000_i64, SAMPLE_RUNS as i64 + 2);
        let name = |i: i64| format!("r{i:03}");
        let job = |run: String, ts: i64| ci_job::ActiveModel { run_id: Set(run), area: Set(String::new()), job: Set("rust-flow 1/29".into()), sha: Set("a".into()), ts: Set(ts), kind: Set("rust-flow".into()), secs: Set(1), queued: Set(0), ..Default::default() };
        ci_job::Entity::insert_many((0..runs).map(|i| job(name(i), now + i)).chain([job("outside".into(), now - 20 * 86_400)])).exec(&store.db).await.unwrap();
        let task = ci_task::ActiveModel { run_id: Set("tasks-only".into()), area: Set(String::new()), task: Set("t".into()), hash: Set("h".into()), sha: Set("a".into()), ts: Set((now + runs) * 1000), job: Set("j".into()), outcome: Set("ran".into()), ms: Set(1), passed: Set(1), ..Default::default() };
        ci_task::Entity::insert(task).exec(&store.db).await.unwrap();
        let sample = |run: String| CiSample { run_id: run, job: "rust-flow 1/29".into(), t: now, cpu: 50.0, mem_used_mb: 1.0, mem_total_mb: None, iowait_pct: None, load1: None, swap_used_mb: None, psi_cpu: None, psi_mem: None, psi_io: None, procs_running: None, read_kb: None, write_kb: None };
        store.record_samples(&(0..runs).map(name).chain(["outside".into(), "tasks-only".into()]).map(sample).collect::<Vec<_>>()).await.unwrap();

        store.prune(14).await.unwrap();

        let mut sampled: Vec<String> = ci_sample::Entity::find().all(&store.db).await.unwrap().into_iter().map(|s| s.run_id).collect();
        sampled.sort();
        let mut expected: Vec<String> = (2..runs).map(name).chain(["tasks-only".into()]).collect();
        expected.sort();
        assert_eq!(sampled, expected);
        let jobs = ci_job::Entity::find().all(&store.db).await.unwrap();
        assert_eq!((jobs.len() as i64, jobs.iter().any(|j| j.run_id == "outside")), (runs, false));
    }

    #[tokio::test]
    async fn given_more_planned_runs_than_the_cap_when_pruned_then_an_older_plan_keeps_what_ran_and_drops_what_did_not() {
        use crate::application::ports::plan::{PlanReader, PlanWriter};
        use crate::infrastructure::repo_plan::tests::plan;
        // Given one run more than the cap, each planned with a target that ran and one that had passed before, and a run outside the window
        let store = store().await;
        let now = 1_800_000_000_i64;
        let job = |run: String, ts: i64| ci_job::ActiveModel { run_id: Set(run), area: Set(String::new()), job: Set("tests 1/1".into()), sha: Set("a".into()), ts: Set(ts), kind: Set("tests".into()), secs: Set(1), queued: Set(0), ..Default::default() };
        let runs: Vec<(String, i64)> = (0..=SAMPLE_RUNS as i64).map(|i| (format!("r{i:03}"), now + i)).chain([("outside".into(), now - 20 * 86_400)]).collect();
        ci_job::Entity::insert_many(runs.iter().map(|(run, ts)| job(run.clone(), *ts))).exec(&store.db).await.unwrap();
        for (run, _) in &runs {
            let mut rows = plan(run, &["a:unit", "b:unit"]);
            rows.targets[1].decision = "saved".into();
            store.record_plan(&rows).await.unwrap();
        }
        // When the store is pruned
        store.prune(14).await.unwrap();
        // Then the oldest run in the window keeps its target that ran, the next keeps both, and the one outside has no plan
        let mut kept = Vec::new();
        for run in ["r000", "r001", "outside"] {
            kept.push(store.plan(run).await.unwrap().map(|rows| rows.targets.into_iter().map(|t| t.target).collect::<Vec<_>>()));
        }
        assert_eq!(kept, [Some(vec!["a:unit".to_string()]), Some(vec!["a:unit".to_string(), "b:unit".to_string()]), None]);
    }
}
