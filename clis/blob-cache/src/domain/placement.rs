//! Which store of a list holds an entry. Each store gets a weight, the inverse of what a GB of cache entries costs there a month
//! (`data/store-prices.json`, a free tier counted first); weighted rendezvous hashing of the entry's key over the stores' names then
//! gives every key its own order of the stores, the same on every machine for the same list, weights and usage. A write goes to the
//! first `writeCopies` stores of that order that take it, a read asks them in that order, and removing a store moves only the keys
//! that store came first for.
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const GB: f64 = 1e9;

/// The committed price table: per provider list prices and free tier, the reference workload they are applied to, and the placement policy.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Prices {
    pub currency: String,
    pub workload: Workload,
    pub placement: Policy,
    /// Billed month-to-date spend per currency at which a provider's cache traffic stops (USD 3, Azure's EUR equivalent).
    pub hard_stop: BTreeMap<String, f64>,
    pub providers: BTreeMap<String, Price>,
}

/// What one GB of cache entries asks of a store in a month.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workload {
    pub why: String,
    pub writes_per_gb_month: f64,
    pub reads_per_gb_month: f64,
    pub egress_gb_per_gb_month: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    /// How many stores a write lands on: 1 stores each entry once, more buys redundancy at that many times the cost.
    pub write_copies: usize,
    /// The share of its list price a GB still costs while a free tier covers it, so the cheapest store is favoured but never takes every key.
    pub free_tier_floor: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Price {
    pub label: String,
    /// Where the cache lives on this provider: its storage account, when it has one, and its container or bucket.
    #[serde(default)]
    pub account: String,
    pub container: String,
    pub storage_gb_month: f64,
    pub class_a_per_million: f64,
    pub class_b_per_million: f64,
    pub egress_gb: f64,
    pub free: Free,
    pub source: String,
    pub checked: String,
    #[serde(default)]
    pub note: String,
}

/// A provider's free allowance per month; egress may also be free up to a multiple of the bytes stored (B2's 3x).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Free {
    pub storage_gb: f64,
    pub class_a: f64,
    pub class_b: f64,
    pub egress_gb: f64,
    pub egress_per_stored_gb: f64,
}

/// What a provider's account has used this month, as `wf ci cost` reports it: it spends the free tier before the cache does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Used {
    pub stored_gb: f64,
    pub class_a: f64,
    pub class_b: f64,
    pub egress_gb: f64,
}

impl Prices {
    pub fn parse(text: &str) -> Result<Prices, String> {
        let prices: Prices = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let workload = [prices.workload.writes_per_gb_month, prices.workload.reads_per_gb_month, prices.workload.egress_gb_per_gb_month];
        if workload.iter().any(|v| !(v.is_finite() && *v >= 0.0)) {
            return Err("the workload rates are numbers of 0 or more".into());
        }
        if prices.placement.write_copies == 0 {
            return Err("placement.writeCopies is 1 or more".into());
        }
        if !(prices.placement.free_tier_floor > 0.0 && prices.placement.free_tier_floor <= 1.0) {
            return Err("placement.freeTierFloor is above 0 and at most 1".into());
        }
        if prices.hard_stop.is_empty() || prices.hard_stop.values().any(|cap| !(cap.is_finite() && *cap > 0.0)) {
            return Err("hardStop names a cap above 0 for each currency".into());
        }
        if prices.providers.is_empty() {
            return Err("the table has no provider".into());
        }
        for (id, price) in &prices.providers {
            let f = price.free;
            let numbers = [price.storage_gb_month, price.class_a_per_million, price.class_b_per_million, price.egress_gb, f.storage_gb, f.class_a, f.class_b, f.egress_gb, f.egress_per_stored_gb];
            if numbers.iter().any(|v| !(v.is_finite() && *v >= 0.0)) {
                return Err(format!("provider {id}: every price and allowance is a number of 0 or more"));
            }
            if !price.source.starts_with("https://") {
                return Err(format!("provider {id}: source is the https page the prices were read from"));
            }
            let date = price.checked.as_bytes();
            if date.len() != 10 || date[4] != b'-' || date[7] != b'-' || !date.iter().enumerate().all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit()) {
                return Err(format!("provider {id}: checked is the YYYY-MM-DD the prices were read"));
            }
            if prices.cost_per_gb(id, 1.0, Used::default()).is_none() {
                return Err(format!("provider {id}: the reference workload costs nothing at list price, so it has no weight"));
            }
        }
        Ok(prices)
    }

    pub fn committed() -> &'static Prices {
        static COMMITTED: OnceLock<Prices> = OnceLock::new();
        COMMITTED.get_or_init(|| Prices::parse(include_str!("../../data/store-prices.json")).expect("clis/blob-cache/data/store-prices.json is a valid price table"))
    }

    pub fn write_copies(&self) -> usize {
        self.placement.write_copies
    }

    /// What one GB of the reference workload costs a month on `provider` when the store takes `load_gb` of it on top of `used`: what a
    /// free tier still covers is free, the rest is billed at list price, and every GB also pays `freeTierFloor` of its list price.
    pub fn cost_per_gb(&self, provider: &str, load_gb: f64, used: Used) -> Option<f64> {
        let price = self.providers.get(provider)?;
        let (w, free) = (&self.workload, price.free);
        let load = if load_gb > 0.0 { load_gb } else { 1.0 };
        let free_egress = free.egress_gb + free.egress_per_stored_gb * (used.stored_gb + load);
        let demands = [
            (load, price.storage_gb_month, free.storage_gb, used.stored_gb),
            (load * w.writes_per_gb_month, price.class_a_per_million / 1e6, free.class_a, used.class_a),
            (load * w.reads_per_gb_month, price.class_b_per_million / 1e6, free.class_b, used.class_b),
            (load * w.egress_gb_per_gb_month, price.egress_gb, free_egress, used.egress_gb),
        ];
        let billed = |amount: f64, rate: f64, free: f64, used: f64| rate * ((used + amount - free).max(0.0) - (used - free).max(0.0));
        let paid: f64 = demands.iter().map(|&(amount, rate, free, used)| billed(amount, rate, free, used)).sum();
        let list: f64 = demands.iter().map(|&(amount, rate, _, _)| amount * rate).sum();
        let cost = (paid + self.placement.free_tier_floor * list) / load;
        (cost.is_finite() && cost > 0.0).then_some(cost)
    }

    pub fn conservative_usage(&self, provider: &str, observed: &Value) -> Used {
        let Some(price) = self.providers.get(provider) else { return Used::default() };
        let number = |key: &str| observed[key].as_f64().filter(|v| v.is_finite() && *v >= 0.0);
        let stored_gb = number("storedBytes").map(|bytes| bytes / GB).unwrap_or(price.free.storage_gb);
        Used {
            stored_gb,
            class_a: number("classA").unwrap_or(price.free.class_a),
            class_b: number("classB").unwrap_or(price.free.class_b),
            egress_gb: number("egressBytes").map(|bytes| bytes / GB).unwrap_or(price.free.egress_gb + price.free.egress_per_stored_gb * stored_gb),
        }
    }

    pub fn storage_list_cost(&self, provider: &str, gb_months: f64) -> Option<f64> {
        (gb_months.is_finite() && gb_months >= 0.0).then(|| self.providers.get(provider).map(|p| gb_months * p.storage_gb_month)).flatten()
    }

    /// One weight per store, in list order: the inverse of `cost_per_gb` for its provider and that provider's use. A store with no
    /// price row (a directory, a PAR link, an unknown host) gets the mean weight of the priced ones, or 1 when none is priced.
    pub fn weights(&self, stores: &[(Option<&str>, Used)], load_gb: f64) -> Vec<f64> {
        let priced: Vec<Option<f64>> = stores.iter().map(|(provider, used)| provider.and_then(|p| self.cost_per_gb(p, load_gb, *used)).map(|cost| 1.0 / cost)).collect();
        let known: Vec<f64> = priced.iter().flatten().copied().collect();
        let fill = if known.is_empty() { 1.0 } else { known.iter().sum::<f64>() / known.len() as f64 };
        priced.into_iter().map(|weight| weight.unwrap_or(fill)).collect()
    }
}

/// Each provider's use this month from one `wf ci cost` line; a provider it could not read is left out.
fn usage_row<'a>(costs: &'a Value, provider: &str) -> &'a Value {
    let rows = costs.get("placement").unwrap_or(costs);
    let row = rows["providers"].as_array().into_iter().flatten().find(|row| row["provider"] == provider).unwrap_or(&Value::Null);
    row.get("placementUsage").filter(|usage| usage.is_object()).unwrap_or(row)
}

/// The providers whose billed month-to-date spend in `wf ci cost` has reached its hard stop: their cache traffic stops. Unbilled or unknown spend never trips it.
pub fn over_budget(costs: &Value) -> Vec<String> {
    let caps = &Prices::committed().hard_stop;
    costs["providers"].as_array().into_iter().flatten().filter_map(|row| {
        let (spend, currency) = (row["spend"].as_f64()?, row["currency"].as_str()?);
        (row["source"] == "billed" && caps.get(currency).is_some_and(|cap| spend >= *cap)).then(|| row["provider"].as_str().map(str::to_string)).flatten()
    }).collect()
}

/// The providers stopped in a placement snapshot (or in a full costs line, which is read for its billed spend).
pub fn stopped(costs: &Value) -> Vec<String> {
    match costs["overBudget"].as_array() {
        Some(list) => list.iter().filter_map(|p| p.as_str().map(str::to_string)).collect(),
        None => over_budget(costs),
    }
}

pub fn used_from_costs(costs: &Value) -> BTreeMap<String, Used> {
    let prices = Prices::committed();
    prices.providers.keys().map(|provider| (provider.clone(), prices.conservative_usage(provider, usage_row(costs, provider)))).collect()
}

pub fn placement_snapshot(costs: &Value) -> Value {
    let providers: Vec<Value> = used_from_costs(costs).into_iter().map(|(provider, used)| {
        let row = usage_row(costs, &provider);
        let assumed: Vec<&str> = ["storedBytes", "classA", "classB", "egressBytes"].into_iter().filter(|key| !row[key].as_f64().is_some_and(|value| value.is_finite() && value >= 0.0)).collect();
        serde_json::json!({"provider":provider,"ok":true,"storedBytes":used.stored_gb * GB,"classA":used.class_a,"classB":used.class_b,"egressBytes":used.egress_gb * GB,"assumedFields":assumed})
    }).collect();
    serde_json::json!({"schemaVersion":1,"kind":"placement-assumptions","generatedAt":costs["generatedAt"],"basis":"Observed usage where available; unmeasured free allowances are treated as consumed. These are placement assumptions, not billing observations.","overBudget":over_budget(costs),"providers":providers})
}

/// The stores in the order `key` uses them. Each scores `weight / -ln(u)`, `u` uniform in (0, 1) from SHA-256 of the store's name and
/// the key, highest first: a store comes first for a share of the keys equal to its share of the weights, and a weight of 0 comes last.
pub fn order(key: &str, stores: &[(&str, f64)]) -> Vec<usize> {
    let mut ranked: Vec<(f64, u64, usize)> = stores
        .iter()
        .enumerate()
        .map(|(i, (name, weight))| {
            let draw = draw(name, key);
            (score(*weight, draw), draw, i)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    ranked.into_iter().map(|(_, _, i)| i).collect()
}

fn draw(name: &str, key: &str) -> u64 {
    let digest = Sha256::new().chain_update(name.as_bytes()).chain_update([0u8]).chain_update(key.as_bytes()).finalize();
    u64::from_be_bytes(digest[..8].try_into().expect("a SHA-256 digest is 32 bytes"))
}

fn score(weight: f64, draw: u64) -> f64 {
    let u = ((draw >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
    if weight > 0.0 && weight.is_finite() { weight / -ln(u) } else { 0.0 }
}

/// ln of a positive normal number from IEEE-rounded `+ - * /` only: `f64::ln` is the platform's libm, which may differ in the last
/// bit between machines and so flip the order of two near-equal scores.
fn ln(x: f64) -> f64 {
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let s = (mantissa - 1.0) / (mantissa + 1.0);
    let (s2, mut term, mut sum) = (s * s, s, 0.0);
    for n in (1..64u32).step_by(2) {
        sum += term / f64::from(n);
        term *= s2;
    }
    2.0 * sum + exponent as f64 * std::f64::consts::LN_2
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const COMMITTED: &str = include_str!("../../data/store-prices.json");
    const PINNED: [[usize; 3]; 8] = [[2, 1, 0], [1, 2, 0], [0, 1, 2], [1, 2, 0], [1, 0, 2], [1, 2, 0], [1, 2, 0], [2, 1, 0]];

    fn keys(n: usize) -> impl Iterator<Item = String> {
        (0..n).map(|i| format!("compiles/g0/{i:016x}"))
    }

    fn firsts(stores: &[(&str, f64)], n: usize) -> Vec<usize> {
        let mut counts = vec![0; stores.len()];
        for key in keys(n) {
            counts[order(&key, stores)[0]] += 1;
        }
        counts
    }

    #[test]
    fn given_the_same_key_and_store_list_when_ordered_on_any_machine_then_the_order_is_the_same() {
        // Given three stores of equal weight, so that every order is as likely as the next
        let stores = [("s3://builds@r2", 1.0), ("s3://builds@b2", 1.0), ("azure://mybuildcache2026/builds", 1.0)];

        // When eight keys are ordered, twice
        let orders: Vec<Vec<usize>> = keys(8).map(|key| order(&key, &stores)).collect();
        let again: Vec<Vec<usize>> = keys(8).map(|key| order(&key, &stores)).collect();

        // Then each order is a permutation of the three stores, the second pass gives the same, and the orders are these pinned ones:
        // this test runs on macOS and on the Linux runners, so a hash or float step that differed between machines fails here
        assert_eq!(orders, again);
        assert!(orders.iter().all(|o| o.iter().copied().collect::<std::collections::BTreeSet<_>>().len() == 3));
        assert_eq!(orders, PINNED);
    }

    #[test]
    fn given_10000_keys_when_ordered_then_each_store_comes_first_for_its_share_of_the_weights_within_two_points() {
        // Given three stores weighted 6, 3 and 1
        let stores = [("r2", 6.0), ("b2", 3.0), ("azure", 1.0)];

        // When 10,000 keys are ordered
        let counts = firsts(&stores, 10_000);

        // Then each store is first for 60%, 30% and 10% of them, give or take 2 points (a binomial spread at n=10,000 is under 0.5 points)
        for (count, expected) in counts.iter().zip([0.6, 0.3, 0.1]) {
            let share = *count as f64 / 10_000.0;
            assert!((share - expected).abs() < 0.02, "{counts:?}");
        }
    }

    #[test]
    fn given_a_store_with_weight_zero_when_keys_are_ordered_then_it_is_never_first_but_always_in_the_order() {
        // Given a store weighted 0 beside two weighted ones
        let stores = [("a", 1.0), ("spare", 0.0), ("b", 1.0)];

        // When 1,000 keys are ordered
        let orders: Vec<Vec<usize>> = keys(1000).map(|key| order(&key, &stores)).collect();

        // Then the spare is last for every key, and still in every order
        assert!(orders.iter().all(|o| o.len() == 3 && o[2] == 1), "{:?}", &orders[..3]);
    }

    #[test]
    fn given_a_list_when_one_store_is_removed_then_only_the_keys_that_store_came_first_for_move() {
        // Given four stores and the first store of 10,000 keys
        let all = [("r2", 5.0), ("b2", 2.0), ("azure", 1.0), ("dav", 2.0)];
        let without_b2 = [("r2", 5.0), ("azure", 1.0), ("dav", 2.0)];
        let name_of = |stores: &[(&str, f64)], key: &str| stores[order(key, stores)[0]].0.to_string();

        // When b2 leaves the list
        let mut moved = 0;
        for key in keys(10_000) {
            let (before, after) = (name_of(&all, &key), name_of(&without_b2, &key));
            // Then a key b2 did not come first for keeps its first store
            if before != "b2" {
                assert_eq!(before, after, "{key}");
            } else {
                moved += 1;
            }
        }

        // And the keys that did move are b2's share, a fifth
        assert!((moved as f64 / 10_000.0 - 0.2).abs() < 0.02, "{moved}");
    }

    #[test]
    fn given_the_committed_table_when_parsed_then_every_row_names_its_source_and_date_and_r2_b2_azure_are_priced() {
        let prices = Prices::committed();
        for id in ["r2", "b2", "azure"] {
            let row = &prices.providers[id];
            assert!(row.source.starts_with("https://") && row.checked.len() == 10, "{id}");
        }
        assert_eq!(prices.write_copies(), 1);
    }

    #[test]
    fn given_the_committed_prices_and_an_8_gb_cache_when_weighed_then_the_cheapest_store_is_first_for_most_keys_and_the_dearest_for_the_fewest() {
        // Given the committed table and the three live providers with nothing used yet
        let prices = Prices::committed();
        let stores = [(Some("r2"), Used::default()), (Some("b2"), Used::default()), (Some("azure"), Used::default())];

        // When they are weighed for an 8 GB cache
        let w = prices.weights(&stores, 8.0);
        let total: f64 = w.iter().sum();

        // Then R2, inside its free tier and with free egress, carries most keys; B2 pays egress past 3x and Azure pays everything else
        assert!(w[0] / total > 0.8, "{w:?}");
        assert!(w[0] > w[1] && w[1] > w[2] && w[2] > 0.0, "{w:?}");
    }

    #[test]
    fn given_billed_spend_when_over_its_cap_then_only_that_provider_is_over_budget() {
        // Given Azure billed past EUR 2.60, R2 billed under USD 3, B2 estimated high and Neon with no amount
        let costs = serde_json::json!({"providers": [
            {"provider": "azure", "source": "billed", "currency": "EUR", "spend": 12.0},
            {"provider": "r2", "source": "billed", "currency": "USD", "spend": 2.99},
            {"provider": "b2", "source": "estimate", "currency": "USD", "spend": 50.0},
            {"provider": "neon", "source": "estimate", "currency": "USD", "spend": null}
        ]});

        // When the budget is read
        let over = over_budget(&costs);

        // Then only the billed provider at or over its cap stops, and the placement snapshot every job reads carries it
        assert_eq!(over, vec!["azure".to_string()]);
        assert_eq!(stopped(&placement_snapshot(&costs)), over);
    }

    #[test]
    fn given_usage_that_spends_a_free_tier_when_weighed_then_that_store_loses_weight() {
        // Given R2 with nothing used, and R2 with its storage and class A allowance already spent this month
        let prices = Prices::committed();
        let spent = Used { stored_gb: 10.0, class_a: 1_000_000.0, class_b: 0.0, egress_gb: 0.0 };

        // When both are weighed for the same cache
        let fresh = prices.weights(&[(Some("r2"), Used::default()), (Some("azure"), Used::default())], 8.0);
        let used = prices.weights(&[(Some("r2"), spent), (Some("azure"), Used::default())], 8.0);

        // Then the spent free tier makes R2's share smaller, and a provider with no free tier is unchanged
        assert!(used[0] / (used[0] + used[1]) < fresh[0] / (fresh[0] + fresh[1]), "{fresh:?} {used:?}");
        assert_eq!(used[1], fresh[1]);
    }

    #[test]
    fn given_stores_without_a_price_row_when_weighed_then_they_get_the_mean_of_the_priced_or_one_alone() {
        let prices = Prices::committed();
        let mixed = prices.weights(&[(Some("r2"), Used::default()), (None, Used::default()), (Some("azure"), Used::default())], 8.0);
        assert!((mixed[1] - (mixed[0] + mixed[2]) / 2.0).abs() < 1e-9, "{mixed:?}");
        assert_eq!(prices.weights(&[(None, Used::default()), (Some("unknown"), Used::default())], 8.0), [1.0, 1.0]);
    }

    #[test]
    fn given_a_cost_report_when_read_then_each_provider_it_could_read_gives_its_month_of_use() {
        let costs = json!({ "providers": [
            { "provider": "r2", "ok": true, "storedBytes": 2_000_000_000u64, "classA": 10, "classB": 20, "egressBytes": 0 },
            { "provider": "b2", "ok": true, "storedBytes": 1_000_000_000u64, "egressBytes": null },
            { "provider": "azure", "ok": false, "reason": "no login" },
        ] });
        let used = used_from_costs(&costs);
        assert_eq!(used["r2"], Used { stored_gb: 2.0, class_a: 10.0, class_b: 20.0, egress_gb: 0.0 });
        assert_eq!(used["b2"].stored_gb, 1.0);
        assert_eq!(used["azure"].egress_gb, Prices::committed().providers["azure"].free.egress_gb);
    }

    #[test]
    fn given_a_table_row_without_its_source_or_date_when_parsed_then_it_is_refused() {
        let mut table: Value = serde_json::from_str(COMMITTED).unwrap();
        table["providers"]["b2"]["source"] = json!("");
        assert!(Prices::parse(&table.to_string()).unwrap_err().contains("b2: source"));
        let mut table: Value = serde_json::from_str(COMMITTED).unwrap();
        table["providers"]["r2"]["checked"] = json!("December");
        assert!(Prices::parse(&table.to_string()).unwrap_err().contains("r2: checked"));
        let mut table: Value = serde_json::from_str(COMMITTED).unwrap();
        table["placement"]["writeCopies"] = json!(0);
        assert!(Prices::parse(&table.to_string()).is_err());
    }
    #[test]
    fn given_partial_cost_evidence_when_used_for_placement_then_unknown_usage_is_not_zero() {
        // Given partial current-schema evidence and a complete usage row without a bill
        let costs = json!({"providers":[
            {"provider":"b2","ok":true,"spend":null,"storedBytes":28e9,"placementUsage":null},
            {"provider":"r2","ok":true,"spend":null,"placementUsage":{"storedBytes":2e9,"classA":10,"classB":20,"egressBytes":0}}
        ]});
        // When deriving placement usage, Then observed bytes remain and unmeasured egress consumes its existing allowance
        let used = used_from_costs(&costs);
        assert_eq!(used["b2"].stored_gb, 28.0);
        assert_eq!(used["b2"].egress_gb, 84.0);
        let prices = Prices::committed();
        let unknown = prices.cost_per_gb("b2", 8.0, used["b2"]).unwrap();
        let falsely_unused = prices.cost_per_gb("b2", 8.0, Used { stored_gb: 28.0, ..Used::default() }).unwrap();
        assert!(unknown > falsely_unused);
        let snapshot = placement_snapshot(&costs);
        assert_eq!(snapshot["kind"], "placement-assumptions");
        assert_eq!(used_from_costs(&snapshot), used);
        assert_eq!(costs["providers"][0]["egressBytes"], Value::Null);
        assert_eq!(used["r2"].stored_gb, 2.0);
        assert!((Prices::committed().storage_list_cost("b2", 1000.0).unwrap() - 6.95).abs() < 1e-9);
    }

}
