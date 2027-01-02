//! What the repository's plans and their dispatch runs cost and reached. A file that cannot be read is left out, so none of these fails.
use crate::application::ports::PlanSource;
use crate::domain::plans::{self, PlanDetail, PlanSummary, RunReport};
use std::convert::Infallible;
use std::sync::Arc;
use use_case::{Handler, Message};

pub struct ListPlans;

impl Message for ListPlans {
    type Output = Vec<PlanSummary>;
    type Error = Infallible;
}

pub struct ListPlansHandler {
    pub plans: Arc<dyn PlanSource>,
}

impl Handler<ListPlans> for ListPlansHandler {
    async fn handle(&self, _: ListPlans) -> Result<Vec<PlanSummary>, Infallible> {
        let (manifests, runs, pricing) = (self.plans.plans().await, self.plans.runs().await, self.plans.pricing().await);
        Ok(manifests.iter().map(|plan| plans::summarize(plan, &runs, &pricing)).collect())
    }
}

pub struct ShowPlan {
    pub slug: String,
}

impl Message for ShowPlan {
    type Output = Option<PlanDetail>;
    type Error = Infallible;
}

pub struct ShowPlanHandler {
    pub plans: Arc<dyn PlanSource>,
}

impl Handler<ShowPlan> for ShowPlanHandler {
    async fn handle(&self, ShowPlan { slug }: ShowPlan) -> Result<Option<PlanDetail>, Infallible> {
        let (manifests, runs, pricing) = (self.plans.plans().await, self.plans.runs().await, self.plans.pricing().await);
        Ok(manifests.iter().find(|plan| plan.slug == slug).map(|plan| plans::detail(plan, &runs, &pricing)))
    }
}

pub struct ShowRun {
    pub run_id: String,
}

impl Message for ShowRun {
    type Output = Option<RunReport>;
    type Error = Infallible;
}

pub struct ShowRunHandler {
    pub plans: Arc<dyn PlanSource>,
}

impl Handler<ShowRun> for ShowRunHandler {
    async fn handle(&self, ShowRun { run_id }: ShowRun) -> Result<Option<RunReport>, Infallible> {
        let (runs, pricing) = (self.plans.runs().await, self.plans.pricing().await);
        Ok(runs.iter().find(|run| run.run_id == run_id).map(|run| plans::run_report(run, &pricing)))
    }
}
