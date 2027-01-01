use async_trait::async_trait;
use reporting_core::application::ports::PlanSource;
use crate::infrastructure::ListPrices;
use reporting_core::domain::plans::{DispatchRun, PlanManifest, Pricing};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Plans and dispatch runs, read from the repository on every request (they change while the service runs), and the prices of their models.
pub struct PlanFiles {
    root: PathBuf,
    prices: Arc<ListPrices>,
}

impl PlanFiles {
    pub fn new(root: PathBuf, prices: ListPrices) -> Self {
        Self { root, prices: Arc::new(prices) }
    }
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn read_plans(root: &Path) -> Vec<PlanManifest> {
    let Ok(entries) = std::fs::read_dir(root.join("docs/plans")) else { return Vec::new() };
    let mut plans: Vec<PlanManifest> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        // A torn or foreign manifest is skipped, never fatal.
        .filter_map(|entry| PlanManifest::from_value(&read_json(&entry.path().join("manifest.json"))?))
        .collect();
    plans.sort_by(|a, b| a.slug.cmp(&b.slug));
    plans
}

fn read_runs(root: &Path) -> Vec<DispatchRun> {
    let Ok(log) = std::fs::read_to_string(root.join(".agents/tmp/opencode-dispatch-runs.jsonl")) else { return Vec::new() };
    log.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .filter_map(|record| DispatchRun::from_value(&record))
        .collect()
}

#[async_trait]
impl PlanSource for PlanFiles {
    async fn plans(&self) -> Vec<PlanManifest> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || read_plans(&root)).await.unwrap_or_default()
    }

    async fn runs(&self) -> Vec<DispatchRun> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || read_runs(&root)).await.unwrap_or_default()
    }

    async fn pricing(&self) -> Arc<Pricing> {
        let prices = self.prices.clone();
        tokio::task::spawn_blocking(move || prices.read()).await.unwrap_or_default()
    }
}
