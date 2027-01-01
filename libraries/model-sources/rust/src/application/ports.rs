use rca_ladder::subscription::Subscription;
use rca_ladder::table::{Catalogue, Offers};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The public catalogue, reduced to the providers of the subscriptions we hold.
pub trait Prices {
    fn catalogue(&self, held: &[Subscription]) -> Result<Catalogue, String>;
}

/// The models each subscription says it offers, by subscription name.
pub trait Listing {
    fn offers(&self, held: &[Subscription]) -> BTreeMap<String, Result<BTreeSet<String>, String>>;
}

/// The last answer, kept between runs.
pub trait Kept {
    fn read(&self) -> Option<Answer>;
    fn write(&self, answer: &Answer) -> Result<(), String>;
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// When every source last answered, in milliseconds since 1970; the answer is good for a day from then.
    pub asked_at: i64,
    pub catalogue: Catalogue,
    pub offers: Offers,
}
