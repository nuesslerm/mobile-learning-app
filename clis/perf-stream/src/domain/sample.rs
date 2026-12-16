use serde::{Deserialize, Serialize};

/// One second of the app's perf, as the app sends it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sample {
    pub t: u64,
    pub js_fps: f64,
    pub ui_fps: f64,
    pub cpu: f64,
    pub mem_mb: f64,
    pub commits: u64,
    pub renders: u64,
    pub render_ms: f64,
    pub top: Vec<FunctionTime>,
    /// When the profiling window behind `top` began (Unix ms); a window can span several samples.
    pub top_from: u64,
    pub events: Vec<TraceEvent>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FunctionTime {
    pub name: String,
    pub self_ms: f64,
}

/// A finished span of the app (an HTTP call, a screen's load) placed on the samples' time axis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TraceEvent {
    pub t: f64,
    pub duration_ms: f64,
    pub name: String,
    pub error: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_sample_with_trace_events_when_parsed_and_serialized_then_the_events_survive() {
        let json = r#"{"t":5,"events":[{"t":4100.5,"durationMs":40.0,"name":"GET /x","error":true}]}"#;
        let sample: Sample = serde_json::from_str(json).unwrap();
        let again: Sample = serde_json::from_str(&serde_json::to_string(&sample).unwrap()).unwrap();
        assert_eq!(again.events, vec![TraceEvent { t: 4100.5, duration_ms: 40.0, name: "GET /x".into(), error: true }]);
    }

    #[test]
    fn given_a_sample_from_an_older_app_when_parsed_then_it_has_no_events() {
        assert!(serde_json::from_str::<Sample>(r#"{"t":5}"#).unwrap().events.is_empty());
    }
}
