//! Free-form gauge readings of a CI run: the same record the gauges send to the metrics source, two labels (`scope`, `name`) under one `metric`.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CiMetric {
    pub run_id: String,
    pub ts: i64,
    pub metric: String,
    pub scope: String,
    pub name: String,
    pub value: f64,
}
