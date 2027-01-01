//! models.dev: one file with every provider's models, under the names `opencode` uses.
use crate::application::ports::Prices;
use rca_ladder::subscription::Subscription;
use rca_ladder::table::{Catalogue, Facts, Price};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

const URL: &str = "https://models.dev/api.json";
const WITHIN: Duration = Duration::from_secs(60);
/// The whole file is about 8 MB today.
const LARGEST: u64 = 64 * 1024 * 1024;

#[derive(Deserialize)]
struct Provider {
    #[serde(default)]
    models: BTreeMap<String, Model>,
}

#[derive(Deserialize)]
struct Model {
    #[serde(default)]
    tool_call: bool,
    #[serde(default)]
    modalities: Modalities,
    #[serde(default)]
    limit: Limit,
    cost: Option<Cost>,
    /// The same model at its maker: `moonshotai/kimi-k3`.
    canonical_model_id: Option<String>,
}

#[derive(Default, Deserialize)]
struct Modalities {
    #[serde(default)]
    input: Vec<String>,
}

#[derive(Default, Deserialize)]
struct Limit {
    #[serde(default)]
    context: u64,
}

#[derive(Deserialize)]
struct Cost {
    #[serde(default)]
    input: f64,
    #[serde(default)]
    output: f64,
    cache_read: Option<f64>,
}

impl Model {
    /// A plan lists its models at zero; that is not what they cost.
    fn price(&self) -> Option<Price> {
        self.cost.as_ref().filter(|c| c.input > 0.0 || c.output > 0.0).map(|c| Price { input: c.input, output: c.output, cache_read: c.cache_read })
    }
}

/// The price a model has elsewhere: at its maker, else the lowest anyone asks for the same model.
fn price_elsewhere(all: &HashMap<String, Provider>, canonical: &str) -> Option<Price> {
    let at_maker = canonical.split_once('/').and_then(|(maker, name)| all.get(maker)?.models.get(name)?.price());
    at_maker.or_else(|| {
        all.values()
            .flat_map(|p| p.models.values())
            .filter(|m| m.canonical_model_id.as_deref() == Some(canonical))
            .filter_map(Model::price)
            .min_by(|a, b| a.blended().total_cmp(&b.blended()))
    })
}

fn catalogue_of(all: &HashMap<String, Provider>, held: &[Subscription]) -> Catalogue {
    let mut catalogue = Catalogue::new();
    for provider in held.iter().map(|s| &s.provider) {
        for (name, m) in all.get(provider).into_iter().flat_map(|p| &p.models) {
            let facts = Facts {
                image: m.modalities.input.iter().any(|kind| kind == "image"),
                tools: m.tool_call,
                context: m.limit.context,
                price: m.price().or_else(|| price_elsewhere(all, m.canonical_model_id.as_deref()?)),
            };
            catalogue.insert(format!("{provider}/{name}"), facts);
        }
    }
    catalogue
}

pub struct ModelsDev {
    url: String,
}

impl Default for ModelsDev {
    fn default() -> Self {
        ModelsDev::at(URL)
    }
}

impl ModelsDev {
    pub fn at(url: impl Into<String>) -> Self {
        ModelsDev { url: url.into() }
    }
}

impl Prices for ModelsDev {
    fn catalogue(&self, held: &[Subscription]) -> Result<Catalogue, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(WITHIN)).build().into();
        let fail = |why: String| format!("{}: {why}", self.url);
        let mut response = agent.get(&self.url).call().map_err(|e| fail(e.to_string()))?;
        let body = response.body_mut().with_config().limit(LARGEST).read_to_vec().map_err(|e| fail(e.to_string()))?;
        let all: HashMap<String, Provider> = serde_json::from_slice(&body).map_err(|e| fail(format!("not the catalogue: {e}")))?;
        let catalogue = catalogue_of(&all, held);
        if catalogue.is_empty() {
            return Err(fail("names none of our providers".into()));
        }
        Ok(catalogue)
    }
}
