//! The subscriptions we hold and the two rules about models that nothing can look up (`data/subscriptions.json`).
use rca_core::text::has_word;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SUBSCRIPTIONS_JSON: &str = include_str!("../../data/subscriptions.json");

/// The command line a subscription's models run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Route {
    Opencode,
    Claude,
    Codex,
}

/// Flat-rate sorts first: a turn on it costs nothing more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Billing {
    FlatRate,
    PayPerUse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Subscription {
    pub name: String,
    /// What the route and the catalogue call the provider: the part of a model id before the slash.
    pub provider: String,
    pub route: Route,
    /// The variable the secrets registry keeps the credential under.
    pub env_var: String,
    pub billing: Billing,
    /// When a used-up allowance comes back, as `pool_ledger::cold_window_for_reset_hint` reads it.
    pub reset_hint: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Subscriptions {
    pub subscriptions: Vec<Subscription>,
    only_when_named: Vec<String>,
    only_on_route: BTreeMap<String, Route>,
}

/// The list the repository ships.
pub fn subscriptions() -> Subscriptions {
    serde_json::from_str(SUBSCRIPTIONS_JSON).expect("subscriptions.json is valid")
}

/// Model ids spell a family as a word of its own: `claude-opus-5-6`.
fn is_of(family: &str, model: &str) -> bool {
    has_word(&model.to_lowercase(), family)
}

impl Subscriptions {
    /// Whether a ladder may pick the model; one that may not still runs when a caller names it.
    pub fn automatic(&self, model: &str) -> bool {
        !self.only_when_named.iter().any(|family| is_of(family, model))
    }

    /// Whether the model may run on the route at all.
    pub fn allowed_on(&self, route: Route, model: &str) -> bool {
        self.only_on_route.iter().filter(|(family, _)| is_of(family, model)).all(|(_, only)| *only == route)
    }
}
