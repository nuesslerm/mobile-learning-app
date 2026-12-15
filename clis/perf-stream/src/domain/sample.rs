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
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FunctionTime {
    pub name: String,
    pub self_ms: f64,
}
