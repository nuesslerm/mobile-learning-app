//! What Tamagui's compiler left in the iOS bundle of each run (`wf ci compiler-output`), for the dashboard's compiler card.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

use super::metrics::CiMetric;

/// The gauge `wf ci compiler-output` writes: one reading per measure under the skin of the build.
pub const COMPILER_METRIC: &str = "ci.compiler.output";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct CiCompilerPoint {
    pub run_id: String,
    pub ts: i64,
    pub skin: String,
    /// Stacks the compiler left to the runtime, `XStack` and `YStack` together.
    pub runtime_stacks: f64,
    pub hoisted_styles: f64,
    pub theme_bound_views: f64,
    pub bundle_bytes: f64,
}

/// One point per run and skin, newest first, from the compiler readings among `rows`; a run that lacks a measure is left out.
pub fn compiler_points(rows: &[CiMetric]) -> Vec<CiCompilerPoint> {
    let mut by_build = BTreeMap::<(String, String), (i64, BTreeMap<&str, f64>)>::new();
    for row in rows.iter().filter(|r| r.metric == COMPILER_METRIC) {
        let entry = by_build.entry((row.run_id.clone(), row.scope.clone())).or_default();
        entry.0 = entry.0.max(row.ts);
        entry.1.insert(row.name.as_str(), row.value);
    }
    let mut points: Vec<CiCompilerPoint> = by_build
        .into_iter()
        .filter_map(|((run_id, skin), (ts, m))| {
            Some(CiCompilerPoint {
                run_id,
                ts,
                skin,
                runtime_stacks: m.get("runtime_xstack")? + m.get("runtime_ystack")?,
                hoisted_styles: *m.get("hoisted_styles")?,
                theme_bound_views: *m.get("stable_style_views")?,
                bundle_bytes: *m.get("bundle_bytes")?,
            })
        })
        .collect();
    points.sort_by(|a, b| (b.ts, &b.run_id).cmp(&(a.ts, &a.run_id)));
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(run: &str, ts: i64, skin: &str, name: &str, value: f64) -> CiMetric {
        CiMetric { run_id: run.into(), ts, metric: COMPILER_METRIC.into(), scope: skin.into(), name: name.into(), value }
    }

    fn build(run: &str, ts: i64, hoisted: f64) -> Vec<CiMetric> {
        vec![
            reading(run, ts, "tamagui", "runtime_xstack", 52.0),
            reading(run, ts, "tamagui", "runtime_ystack", 48.0),
            reading(run, ts, "tamagui", "hoisted_styles", hoisted),
            reading(run, ts, "tamagui", "stable_style_views", 208.0),
            reading(run, ts, "tamagui", "bundle_bytes", 14_090_535.0),
        ]
    }

    #[test]
    fn given_the_readings_of_two_runs_when_pointed_then_each_run_is_one_point_newest_first_with_the_stacks_summed() {
        let mut rows = build("1", 10, 484.0);
        rows.extend(build("2", 20, 619.0));
        rows.push(CiMetric { run_id: "2".into(), ts: 20, metric: "ci.nx.tasks".into(), scope: "x".into(), name: "hit".into(), value: 1.0 });

        let points = compiler_points(&rows);

        assert_eq!(points.iter().map(|p| (p.run_id.as_str(), p.hoisted_styles, p.runtime_stacks)).collect::<Vec<_>>(), vec![("2", 619.0, 100.0), ("1", 484.0, 100.0)]);
    }

    #[test]
    fn given_a_run_that_lacks_a_measure_when_pointed_then_it_is_left_out() {
        let rows = vec![reading("1", 10, "tamagui", "hoisted_styles", 5.0)];

        assert!(compiler_points(&rows).is_empty());
    }
}
