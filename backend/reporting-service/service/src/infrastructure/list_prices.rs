use model_sources::Prices;
use reporting_core::domain::plans::{ModelPricing, Pricing};
use rca_ladder::subscription::subscriptions;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The list prices of the models we hold a subscription for, asked for once a day; when the catalogue does not answer, the last ones stay.
pub struct ListPrices {
    catalogue: Box<dyn Prices + Send + Sync>,
    known: Mutex<Option<(Instant, Arc<Pricing>)>>,
}

impl ListPrices {
    pub fn new(catalogue: Box<dyn Prices + Send + Sync>) -> Self {
        Self { catalogue, known: Mutex::default() }
    }

    /// Blocks while the catalogue is asked; requests that come together wait for one answer.
    pub fn read(&self) -> Arc<Pricing> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let last = match known.as_ref() {
            Some((asked, prices)) if asked.elapsed() < DAY => return prices.clone(),
            Some((_, prices)) => prices.clone(),
            None => Arc::default(),
        };
        match self.catalogue.catalogue(&subscriptions().subscriptions) {
            Ok(models) => {
                let prices = models.into_iter().filter_map(|(model, facts)| {
                    let price = facts.price?;
                    Some((model, ModelPricing { input_per_mtok: price.input, output_per_mtok: price.output, cache_read_per_mtok: price.cache_read }))
                });
                let prices: Arc<Pricing> = Arc::new(prices.collect());
                *known = Some((Instant::now(), prices.clone()));
                prices
            }
            Err(why) => {
                tracing::warn!(why, "prices.unavailable");
                last
            }
        }
    }
}
