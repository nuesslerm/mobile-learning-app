use super::breaker::Degraded;
use super::kind::Kind;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The committed limits (`data/budget.json`): what the cache may store, send and keep.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budget {
    /// The kill switch: false sends nothing.
    pub enabled: bool,
    pub stored_bytes: u64,
    pub requests_per_month: u64,
    pub requests_per_run: u64,
    pub bytes_per_run: u64,
    kinds: BTreeMap<String, KindBudget>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KindBudget {
    prefix: String,
    ttl_days: u32,
    max_entry_bytes: u64,
    /// A kind whose run is many small calls (the compiler's) sets its own per-run limits.
    #[serde(default)]
    requests_per_run: Option<u64>,
    #[serde(default)]
    bytes_per_run: Option<u64>,
}

impl Budget {
    /// A budget with one row for every kind and none for a kind that does not exist.
    pub fn parse(text: &str) -> Result<Budget, String> {
        let budget: Budget = serde_json::from_str(text).map_err(|e| e.to_string())?;
        for kind in Kind::ALL {
            if !budget.kinds.contains_key(kind.name()) {
                return Err(format!("budget has no row for kind {}", kind.name()));
            }
        }
        if let Some(extra) = budget.kinds.keys().find(|k| Kind::named(k).is_none()) {
            return Err(format!("budget has a row for unknown kind {extra}"));
        }
        Ok(budget)
    }

    pub fn committed() -> &'static Budget {
        static COMMITTED: OnceLock<Budget> = OnceLock::new();
        COMMITTED.get_or_init(|| Budget::parse(include_str!("../../data/budget.json")).expect("clis/blob-cache/data/budget.json is a valid budget"))
    }

    pub fn prefix(&self, kind: Kind) -> &str {
        &self.kinds[kind.name()].prefix
    }

    pub fn ttl_days(&self, kind: Kind) -> u32 {
        self.kinds[kind.name()].ttl_days
    }

    pub fn max_entry_bytes(&self, kind: Kind) -> u64 {
        self.kinds[kind.name()].max_entry_bytes
    }

    /// The budget of a run of `kind`: the committed per-run limits, unless the kind's row sets its own.
    pub fn for_kind_run(&self, kind: Kind) -> Budget {
        let row = &self.kinds[kind.name()];
        let mut budget = self.clone();
        budget.requests_per_run = row.requests_per_run.unwrap_or(budget.requests_per_run);
        budget.bytes_per_run = row.bytes_per_run.unwrap_or(budget.bytes_per_run);
        budget
    }
}

/// What one run has spent against `requests_per_run` and `bytes_per_run`.
#[derive(Debug)]
pub struct Meter {
    requests: u64,
    bytes: u64,
    max_requests: u64,
    max_bytes: u64,
}

impl Meter {
    pub fn new(budget: &Budget) -> Meter {
        Meter { requests: 0, bytes: 0, max_requests: budget.requests_per_run, max_bytes: budget.bytes_per_run }
    }

    /// Charges `requests` that send `outgoing` bytes, or refuses without charging when the run would pass a limit.
    pub fn admit(&mut self, requests: u64, outgoing: u64) -> Result<(), Degraded> {
        if self.requests.saturating_add(requests) > self.max_requests || self.bytes.saturating_add(outgoing) > self.max_bytes {
            return Err(Degraded::Budget);
        }
        self.requests += requests;
        self.bytes += outgoing;
        Ok(())
    }

    /// Bytes that came back; the next `admit` refuses once they are over the limit.
    pub fn received(&mut self, bytes: u64) {
        self.bytes = self.bytes.saturating_add(bytes);
    }

    pub fn requests(&self) -> u64 {
        self.requests
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const COMMITTED: &str = include_str!("../../data/budget.json");

    fn edited(change: impl FnOnce(&mut Value)) -> String {
        let mut value: Value = serde_json::from_str(COMMITTED).unwrap();
        change(&mut value);
        value.to_string()
    }

    #[test]
    fn given_the_committed_budget_when_it_is_parsed_then_every_kind_has_a_row() {
        let budget = Budget::committed();
        assert!(Kind::ALL.iter().all(|kind| budget.ttl_days(*kind) > 0 && budget.max_entry_bytes(*kind) > 0));
    }

    #[test]
    fn given_a_budget_without_a_row_for_a_kind_when_it_is_parsed_then_it_is_refused_naming_the_kind() {
        let text = edited(|v| {
            v["kinds"].as_object_mut().unwrap().remove("compiler");
        });
        assert_eq!(Budget::parse(&text).unwrap_err(), "budget has no row for kind compiler");
    }

    #[test]
    fn given_a_budget_with_a_row_for_an_unknown_kind_when_it_is_parsed_then_it_is_refused() {
        let text = edited(|v| v["kinds"]["bogus"] = json!({ "prefix": "bogus", "ttlDays": 1, "maxEntryBytes": 1 }));
        assert_eq!(Budget::parse(&text).unwrap_err(), "budget has a row for unknown kind bogus");
    }

    #[test]
    fn given_a_kind_with_its_own_per_run_limits_when_its_run_budget_is_asked_then_those_replace_the_shared_ones() {
        let budget = Budget::committed();
        assert_eq!(budget.for_kind_run(Kind::Compiler).requests_per_run, 5000);
        assert_eq!(budget.for_kind_run(Kind::Targets).requests_per_run, budget.requests_per_run);
    }

    #[test]
    fn given_a_meter_when_received_bytes_are_counted_then_the_total_includes_them() {
        let mut meter = Meter::new(Budget::committed());
        meter.admit(1, 10).unwrap();
        meter.received(5);
        assert_eq!((meter.requests(), meter.bytes()), (1, 15));
    }

    #[test]
    fn given_a_meter_when_a_request_would_pass_a_limit_then_it_is_refused_and_nothing_is_charged() {
        let mut meter = Meter::new(&Budget::parse(&edited(|v| {
            v["requestsPerRun"] = json!(2);
            v["bytesPerRun"] = json!(100);
        }))
        .unwrap());
        assert!(meter.admit(1, 60).is_ok());
        assert!(meter.admit(1, 60).is_err(), "the second request would send 120 of 100 bytes");
        assert_eq!((meter.requests(), meter.bytes()), (1, 60));
        meter.received(50);
        assert!(meter.admit(1, 1).is_err(), "bytes that came back count against the limit");
    }
}
