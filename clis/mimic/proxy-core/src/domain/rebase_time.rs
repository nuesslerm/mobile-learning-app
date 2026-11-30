use serde_json::Value;
use std::collections::BTreeSet;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

pub struct RebaseTime {
    keys: BTreeSet<String>,
    recorded_ms: i64,
    delta_ms: i64,
    delta_seconds: i64,
}

impl RebaseTime {
    pub fn new(keys: Vec<String>, recorded_at: &str, replay_ms: i64) -> Result<Self, String> {
        let recorded = OffsetDateTime::parse(recorded_at, &Rfc3339).map_err(|e| format!("invalid recording time: {e}"))?;
        let recorded_ms = i64::try_from(recorded.unix_timestamp_nanos().div_euclid(1_000_000)).map_err(|e| e.to_string())?;
        let delta_ms = replay_ms.checked_sub(recorded_ms).ok_or("recording time is out of range")?;
        let delta_seconds = replay_ms.div_euclid(1000) - recorded_ms.div_euclid(1000);
        Ok(Self { keys: keys.into_iter().collect(), recorded_ms, delta_ms, delta_seconds })
    }

    pub fn apply(&self, value: &mut Value) -> bool {
        let mut changed = false;
        match value {
            Value::Object(fields) => {
                for (key, child) in fields {
                    if self.keys.contains(key) {
                        changed |= self.shift(child);
                    }
                    changed |= self.apply(child);
                }
            }
            Value::Array(items) => {
                for child in items {
                    changed |= self.apply(child);
                }
            }
            _ => {}
        }
        changed
    }

    fn shift(&self, value: &mut Value) -> bool {
        let next = match value {
            Value::Number(n) => n.as_i64().and_then(|epoch| {
                let recorded = i128::from(self.recorded_ms);
                let number = i128::from(epoch);
                let milliseconds = (number - recorded).abs();
                let seconds = (number * 1000 - recorded).abs();
                // An integer follows the unit whose timestamp is closer to the recording time.
                let offset = if seconds < milliseconds { self.delta_seconds } else { self.delta_ms };
                epoch.checked_add(offset).map(Value::from)
            }),
            Value::String(text) => OffsetDateTime::parse(text, &Rfc3339).ok()
                .and_then(|date| date.checked_add(Duration::milliseconds(self.delta_ms)))
                .and_then(|date| date.format(&Rfc3339).ok()).map(Value::String),
            _ => None,
        };
        match next {
            Some(next) if next != *value => {
                *value = next;
                true
            }
            _ => false,
        }
    }
}
