//! The model table: what each subscription offers, what the catalogue says about it and which job types it has passed, ranked.
use crate::domain::ladder::{LadderFile, ModelConfig, PoolConfig};
use crate::domain::subscription::{Billing, Subscriptions};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// Every kind of work a ladder exists for.
pub const JOB_TYPES: [&str; 10] = [
    "implementer:unit",
    "implementer:contract",
    "implementer:flow",
    "implementer:integration",
    "implementer:e2e",
    "implementer:visual",
    "judge:text",
    "judge:vision",
    "document",
    "runbook",
];

/// List price in dollars per million tokens.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    /// What a token read from the provider's cache costs, when the catalogue says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<f64>,
}

impl Price {
    /// One number to rank by: an agent reads about three tokens for each one it writes.
    pub fn blended(&self) -> f64 {
        (3.0 * self.input + self.output) / 4.0
    }
}

/// What the catalogue knows about a model.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub image: bool,
    pub tools: bool,
    pub context: u64,
    /// Absent when the catalogue lists none; a plan's own zero is not a price.
    pub price: Option<Price>,
}

/// The catalogue by `provider/model`.
pub type Catalogue = BTreeMap<String, Facts>;
/// The model names each subscription answered with, by subscription.
pub type Offers = BTreeMap<String, BTreeSet<String>>;
/// The job types whose entry test a model passed, by `provider/model`.
pub type Passed = BTreeMap<String, BTreeSet<String>>;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub subscription: String,
    /// `provider/model`, as the route takes it.
    pub model: String,
    pub billing: Billing,
    /// Absent for a model the catalogue does not list.
    pub facts: Option<Facts>,
    /// Whether a ladder may pick it, or only a caller that names it.
    pub automatic: bool,
    pub passed: BTreeSet<String>,
}

impl Row {
    fn price(&self) -> Option<f64> {
        self.facts.as_ref().and_then(|f| f.price).map(|p| p.blended())
    }

    /// Flat-rate first, then the cheaper one; a model without a price goes after those with one.
    fn rank(&self, other: &Row) -> Ordering {
        let price = match (self.price(), other.price()) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            (a, b) => b.is_some().cmp(&a.is_some()),
        };
        self.billing.cmp(&other.billing).then(price).then_with(|| self.model.cmp(&other.model))
    }
}

/// The rows in the order a ladder tries them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelTable {
    pub rows: Vec<Row>,
}

impl ModelTable {
    pub fn build(held: &Subscriptions, offers: &Offers, catalogue: &Catalogue, passed: &Passed) -> Self {
        let mut rows: Vec<Row> = held
            .subscriptions
            .iter()
            .flat_map(|s| offers.get(&s.name).into_iter().flatten().map(move |name| (s, name)))
            .filter(|(s, name)| held.allowed_on(s.route, name))
            .map(|(s, name)| {
                let model = format!("{}/{name}", s.provider);
                Row {
                    subscription: s.name.clone(),
                    billing: s.billing,
                    facts: catalogue.get(&model).cloned(),
                    automatic: held.automatic(name),
                    passed: passed.get(&model).cloned().unwrap_or_default(),
                    model,
                }
            })
            .collect();
        rows.sort_by(Row::rank);
        ModelTable { rows }
    }

    /// The ladders the run loop reads: each job type's models that passed its entry test, in rank order. A dearer model counts as the
    /// stronger one when a run escalates.
    pub fn ladders(&self, held: &Subscriptions) -> LadderFile {
        let pools = held.subscriptions.iter().map(|s| (s.name.clone(), PoolConfig { enabled: None, reset_hint: Some(s.reset_hint.clone()) })).collect();
        let models = self
            .rows
            .iter()
            .map(|r| (r.model.clone(), ModelConfig { pool: r.subscription.clone(), strength: r.price().unwrap_or_default(), automatic: r.automatic }))
            .collect();
        let ladder = |job: &str| self.rows.iter().filter(|r| r.automatic && r.passed.contains(job)).map(|r| r.model.clone()).collect();
        LadderFile { pools, models, ladders: JOB_TYPES.iter().map(|job| (job.to_string(), ladder(job))).collect() }
    }
}
