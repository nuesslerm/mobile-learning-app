use sea_orm::ActiveValue::Set;
use sea_orm::{ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder, TransactionTrait};

use super::entities::{ci_plan, ci_plan_job, ci_plan_target};
use super::repo::SqliteCiStore;
use crate::application::ports::StoreError;
use crate::application::ports::plan::{PlanReader, PlanWriter};
use crate::domain::plan::{CiPlan, CiPlanJob, CiPlanRows, CiPlanTarget};

fn backend(e: DbErr) -> StoreError {
    StoreError::Backend(e.to_string())
}

/// SQLite caps bound variables per statement, so rows go in small chunks.
const CHUNK: usize = 500;

/// The columns that hold a list keep one entry per line.
fn lines(entries: &[String]) -> String {
    entries.join("\n")
}

fn entries(lines: &str) -> Vec<String> {
    lines.lines().map(str::to_string).collect()
}

impl From<CiPlan> for ci_plan::ActiveModel {
    fn from(p: CiPlan) -> Self {
        Self { run_id: Set(p.run_id), sha: Set(p.sha), ts: Set(p.ts), work_s: Set(p.work_s), at_once: Set(p.at_once), unmeasured_s: Set(p.unmeasured_s), cache_off: Set(p.cache_off) }
    }
}

impl From<ci_plan::Model> for CiPlan {
    fn from(m: ci_plan::Model) -> Self {
        Self { run_id: m.run_id, sha: m.sha, ts: m.ts, work_s: m.work_s, at_once: m.at_once, unmeasured_s: m.unmeasured_s, cache_off: m.cache_off }
    }
}

impl From<CiPlanJob> for ci_plan_job::ActiveModel {
    fn from(j: CiPlanJob) -> Self {
        Self { run_id: Set(j.run_id), job: Set(j.job), job_group: Set(j.job_group), tools: Set(lines(&j.tools)), seconds: Set(j.seconds), install_s: Set(j.install_s) }
    }
}

impl From<ci_plan_job::Model> for CiPlanJob {
    fn from(m: ci_plan_job::Model) -> Self {
        Self { run_id: m.run_id, job: m.job, job_group: m.job_group, tools: entries(&m.tools), seconds: m.seconds, install_s: m.install_s }
    }
}

impl From<CiPlanTarget> for ci_plan_target::ActiveModel {
    fn from(t: CiPlanTarget) -> Self {
        Self {
            run_id: Set(t.run_id),
            target: Set(t.target),
            hash: Set(t.hash),
            suite: Set(t.suite),
            job: Set(t.job),
            decision: Set(t.decision),
            why: Set(t.why),
            changed: Set(lines(&t.changed)),
            changed_count: Set(t.changed_count),
            seconds: Set(t.seconds),
            measured: Set(t.measured),
            fresh: Set(t.fresh),
        }
    }
}

impl From<ci_plan_target::Model> for CiPlanTarget {
    fn from(m: ci_plan_target::Model) -> Self {
        Self {
            run_id: m.run_id,
            target: m.target,
            hash: m.hash,
            suite: m.suite,
            job: m.job,
            decision: m.decision,
            why: m.why,
            changed: entries(&m.changed),
            changed_count: m.changed_count,
            seconds: m.seconds,
            measured: m.measured,
            fresh: m.fresh,
        }
    }
}

/// Drops the plan of one run, so a new one never mixes with it.
pub(super) async fn forget(db: &impl ConnectionTrait, run_id: &str) -> Result<(), DbErr> {
    ci_plan::Entity::delete_by_id(run_id).exec(db).await?;
    ci_plan_job::Entity::delete_many().filter(ci_plan_job::Column::RunId.eq(run_id)).exec(db).await?;
    ci_plan_target::Entity::delete_many().filter(ci_plan_target::Column::RunId.eq(run_id)).exec(db).await.map(|_| ())
}

#[async_trait::async_trait]
impl PlanWriter for SqliteCiStore {
    async fn record_plan(&self, plan: &CiPlanRows) -> Result<(), StoreError> {
        let tx = self.db.begin().await.map_err(backend)?;
        forget(&tx, &plan.plan.run_id).await.map_err(backend)?;
        ci_plan::Entity::insert(ci_plan::ActiveModel::from(plan.plan.clone())).exec_without_returning(&tx).await.map_err(backend)?;
        for chunk in plan.jobs.chunks(CHUNK) {
            ci_plan_job::Entity::insert_many(chunk.iter().cloned().map(ci_plan_job::ActiveModel::from)).exec_without_returning(&tx).await.map_err(backend)?;
        }
        for chunk in plan.targets.chunks(CHUNK) {
            ci_plan_target::Entity::insert_many(chunk.iter().cloned().map(ci_plan_target::ActiveModel::from)).exec_without_returning(&tx).await.map_err(backend)?;
        }
        tx.commit().await.map_err(backend)
    }
}

#[async_trait::async_trait]
impl PlanReader for SqliteCiStore {
    async fn plan(&self, run_id: &str) -> Result<Option<CiPlanRows>, StoreError> {
        let Some(plan) = ci_plan::Entity::find_by_id(run_id).one(&self.db).await.map_err(backend)? else { return Ok(None) };
        let jobs = ci_plan_job::Entity::find().filter(ci_plan_job::Column::RunId.eq(run_id)).order_by_asc(ci_plan_job::Column::Job).all(&self.db).await.map_err(backend)?;
        let targets = ci_plan_target::Entity::find().filter(ci_plan_target::Column::RunId.eq(run_id)).order_by_asc(ci_plan_target::Column::Target).all(&self.db).await.map_err(backend)?;
        Ok(Some(CiPlanRows { plan: plan.into(), jobs: jobs.into_iter().map(Into::into).collect(), targets: targets.into_iter().map(Into::into).collect() }))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn plan(run: &str, targets: &[&str]) -> CiPlanRows {
        CiPlanRows {
            plan: CiPlan { run_id: run.into(), sha: "abc".into(), ts: 5, work_s: 210, at_once: 40, unmeasured_s: 30, cache_off: None },
            jobs: vec![CiPlanJob { run_id: run.into(), job: "tests 1/1".into(), job_group: "tests".into(), tools: vec!["ffmpeg".into(), "rust".into()], seconds: 80, install_s: 20 }],
            targets: targets
                .iter()
                .map(|target| CiPlanTarget {
                    run_id: run.into(),
                    target: target.to_string(),
                    hash: "h".into(),
                    suite: "unit".into(),
                    job: Some("tests 1/1".into()),
                    decision: "run".into(),
                    why: "2 files it reads changed".into(),
                    changed: vec!["a.rs".into(), "b.rs".into()],
                    changed_count: 2,
                    seconds: Some(60),
                    measured: true,
                    fresh: false,
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn given_a_stored_plan_when_read_then_it_returns_whole_and_a_run_without_one_has_none() {
        // Given the plan of one run
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        store.record_plan(&plan("7", &["a:unit", "b:unit"])).await.unwrap();
        // When it and an older run are read, then the plan is what was stored and the older run has none
        assert_eq!(store.plan("7").await.unwrap(), Some(plan("7", &["a:unit", "b:unit"])));
        assert_eq!(store.plan("6").await.unwrap(), None);
    }

    #[tokio::test]
    async fn given_a_run_attempted_again_when_its_new_plan_is_stored_then_nothing_of_the_old_one_is_left() {
        // Given a first plan of two targets, and more targets than one statement takes in the plan of another run
        let store = SqliteCiStore::connect("sqlite::memory:").await.unwrap();
        let many: Vec<String> = (0..CHUNK + 1).map(|i| format!("t{i:04}:unit")).collect();
        let other = plan("8", &many.iter().map(String::as_str).collect::<Vec<_>>());
        store.record_plan(&plan("7", &["a:unit", "b:unit"])).await.unwrap();
        store.record_plan(&other).await.unwrap();
        // When the run is planned again with one, then only that one is stored and the other run keeps its plan
        store.record_plan(&plan("7", &["b:unit"])).await.unwrap();
        assert_eq!(store.plan("7").await.unwrap(), Some(plan("7", &["b:unit"])));
        assert_eq!(store.plan("8").await.unwrap(), Some(other));
    }
}
