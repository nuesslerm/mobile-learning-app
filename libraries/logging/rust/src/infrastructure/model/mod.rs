//! Closed, versioned metadata for one invocation. Payloads live outside telemetry.
use crate::{redact::Redactor, MetricsSink, Reading};
use serde_json::Value;
use std::{sync::LazyLock, time::SystemTime};

pub struct Invocation(Value);

macro_rules! bindings {
    ($($name:ident => ($ty:ty, $read:ident, $key:literal),)*) => {
        impl Invocation {
            $(pub fn $name(&self) -> Option<$ty> { self.0[stringify!($name)].$read() })*

            #[cfg(feature = "service")]
            pub fn span() -> tracing::Span {
                tracing::info_span!("llm.chat", otel.kind="client", openinference.span.kind="LLM",
                    $($key = tracing::field::Empty,)*)
            }

            /// Call while the original invocation span is entered, including on early return.
            #[cfg(feature = "service")]
            pub fn record(&self) {
                let span = tracing::Span::current();
                $(if let Some(value) = self.$name() { span.record($key, value); })*
                tracing::info!(event="model.invocation", invocation=self.invocation(),
                    outcome=self.outcome(), contract=self.contract(), duration_ms=self.duration_ms());
            }
        }
    };
}

include!("bindings.rs");

static OLD_SCHEMA: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(V1).unwrap());
static SCHEMA: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(CURRENT).unwrap());

fn matches_type(field: &Value, value: &Value) -> bool {
    match field["type"].as_str() {
        Some("string") => value.as_str().is_some_and(|s| {
            static IDENTIFIER: LazyLock<regex::Regex> =
                LazyLock::new(|| regex::Regex::new(SCHEMA["properties"]["invocation"]["pattern"].as_str().unwrap()).unwrap());
            (field["minLength"].as_u64().unwrap()..=field["maxLength"].as_u64().unwrap()).contains(&(s.len() as u64))
                && IDENTIFIER.is_match(s)
        }),
        Some("integer") | Some("number") => value.as_f64().is_some_and(|n| {
            (field["type"] == "number" || value.is_u64())
                && n >= field["minimum"].as_f64().unwrap()
                && n <= field["maximum"].as_f64().unwrap()
        }),
        _ => false,
    }
}

impl Invocation {
    /// Reject unclassified keys. Return only constant diagnostics, never the input.
    pub fn decode(mut record: Value, redactor: &Redactor) -> Result<Self, &'static str> {
        let schema = match record["contract"].as_str() {
            Some(VERSION) => &*SCHEMA,
            Some("1.0.0") => &*OLD_SCHEMA,
            _ => return Err("unsupported invocation contract"),
        };
        let fields = record.as_object_mut().ok_or("expected invocation")?;
        for key in schema["required"].as_array().unwrap() {
            if !fields.contains_key(key.as_str().unwrap()) {
                return Err("missing required field");
            }
        }
        for (name, value) in fields {
            let field = &schema["properties"][name];
            if field["x-privacy"] != "metadata"
                || !matches_type(field, value)
                || field.get("const").is_some_and(|v| v != value)
                || field["enum"].as_array().is_some_and(|items| !items.contains(value))
            {
                return Err("invalid invocation field");
            }
            if let Value::String(s) = value {
                if redactor.field(name, s) != s.as_str() {
                    return Err("redacted invocation field");
                }
            }
        }
        let item = Self(record);
        if item.first_activity_ms() > item.duration_ms()
            || item.first_text_ms() > item.duration_ms()
            || matches!((item.first_activity_ms(),item.first_text_ms()), (Some(a),Some(b)) if a>b)
        {
            return Err("inconsistent invocation clock");
        }
        Ok(item)
    }

    pub fn metadata(&self) -> &Value {
        &self.0
    }

    pub fn metrics(&self, sink: &dyn MetricsSink, at: SystemTime) -> Result<(), String> {
        let readings = [
            ("model.duration_ms", self.duration_ms()),
            ("model.first_text_ms", self.first_text_ms()),
            ("model.first_activity_ms", self.first_activity_ms()),
            ("model.queue_ms", self.queue_ms()),
        ]
        .into_iter()
        .filter_map(|(metric, n)| {
            n.map(|v| Reading {
                metric: metric.into(),
                scope: self.provider().unwrap().into(),
                name: self.outcome().unwrap().into(),
                value: v as f64,
                at,
            })
        })
        .collect::<Vec<_>>();
        sink.record(&readings)
    }
}

/// Times supplied by the adapter are monotonic milliseconds from the same clock origin.
#[derive(Default)]
pub struct Progress {
    pub started: u64,
    pub activity_ms: Option<u64>,
    pub first: Option<u64>,
    pub finished: bool,
    pub error: Option<&'static str>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cost: Option<f64>,
}

impl Progress {
    pub fn starting(started: u64) -> Self {
        Self {
            started,
            ..Self::default()
        }
    }

    pub fn activity(&mut self, now: u64) {
        self.activity_ms.get_or_insert(now);
    }

    pub fn text(&mut self, now: u64) {
        self.activity(now);
        self.first.get_or_insert(now);
    }

    pub fn outcome(&self, expired: bool) -> &'static str {
        if let Some(reason) = self.error {
            reason
        } else if self.finished {
            "finished"
        } else if expired {
            "deadline"
        } else {
            "cancelled"
        }
    }

    /// Keep unavailable usage and first text absent. Identity fields are validated alongside measurements.
    pub fn observation(&self, mut identity: Value, end: u64, expired: bool, redactor: &Redactor) -> Result<Invocation, &'static str> {
        let fields = identity.as_object_mut().ok_or("expected identity")?;
        fields.retain(|_, v| !v.is_null());
        fields.insert("contract".into(), VERSION.into());
        fields.insert("outcome".into(), self.outcome(expired).into());
        fields.insert("duration_ms".into(), end.checked_sub(self.started).ok_or("clock reversed")?.into());
        for (key, time) in [("first_text_ms", self.first), ("first_activity_ms", self.activity_ms)] {
            if let Some(t) = time {
                fields.insert(key.into(), t.checked_sub(self.started).ok_or("clock reversed")?.into());
            }
        }
        for (key, count) in [("input", self.input), ("output", self.output)] {
            if let Some(n) = count {
                fields.insert(key.into(), n.into());
            }
        }
        if let Some(cost) = self.cost {
            fields.insert("reported_cost".into(), cost.into());
        }
        Invocation::decode(identity, redactor)
    }
}
