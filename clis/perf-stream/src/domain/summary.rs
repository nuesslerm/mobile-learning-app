use super::sample::{FunctionTime, Sample};
use serde::Serialize;
use std::collections::BTreeMap;

const JANK_BELOW_FPS: f64 = 40.0;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stat {
    pub avg: f64,
    pub min: f64,
    pub p95: f64,
    pub max: f64,
    pub jank: usize,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub samples: usize,
    pub js_fps: Stat,
    pub ui_fps: Stat,
    pub cpu: Stat,
    pub mem_mb: Stat,
    pub commits: u64,
    pub renders: u64,
    pub render_ms: f64,
    pub top: Vec<FunctionTime>,
}

pub fn stat(values: &[f64]) -> Stat {
    if values.is_empty() {
        return Stat { avg: 0.0, min: 0.0, p95: 0.0, max: 0.0, jank: 0 };
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95 = sorted[((sorted.len() as f64 * 0.95).ceil() as usize).clamp(1, sorted.len()) - 1];
    Stat {
        avg: values.iter().sum::<f64>() / values.len() as f64,
        min: sorted[0],
        p95,
        max: sorted[sorted.len() - 1],
        jank: values.iter().filter(|v| **v < JANK_BELOW_FPS).count(),
    }
}

pub fn summarize(samples: &[Sample], top_n: usize) -> Summary {
    let column = |f: fn(&Sample) -> f64| samples.iter().map(f).collect::<Vec<_>>();
    let mut by_name: BTreeMap<&str, f64> = BTreeMap::new();
    for function in samples.iter().flat_map(|s| &s.top) {
        *by_name.entry(&function.name).or_default() += function.self_ms;
    }
    let mut top: Vec<FunctionTime> = by_name.into_iter().map(|(name, self_ms)| FunctionTime { name: name.into(), self_ms }).collect();
    top.sort_by(|a, b| b.self_ms.total_cmp(&a.self_ms));
    top.truncate(top_n);
    Summary {
        samples: samples.len(),
        js_fps: stat(&column(|s| s.js_fps)),
        ui_fps: stat(&column(|s| s.ui_fps)),
        cpu: Stat { jank: 0, ..stat(&column(|s| s.cpu)) },
        mem_mb: Stat { jank: 0, ..stat(&column(|s| s.mem_mb)) },
        commits: samples.iter().map(|s| s.commits).sum(),
        renders: samples.iter().map(|s| s.renders).sum(),
        render_ms: samples.iter().map(|s| s.render_ms).sum(),
        top,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(js_fps: f64, top: &[(&str, f64)]) -> Sample {
        Sample { js_fps, commits: 2, renders: 10, render_ms: 4.0, top: top.iter().map(|(n, ms)| FunctionTime { name: (*n).into(), self_ms: *ms }).collect(), ..Sample::default() }
    }

    #[test]
    fn given_samples_when_summarized_then_stats_and_totals_cover_the_run() {
        let summary = summarize(&[sample(60.0, &[]), sample(30.0, &[]), sample(59.0, &[])], 5);
        assert_eq!((summary.samples, summary.commits, summary.renders), (3, 6, 30));
        assert_eq!((summary.js_fps.min, summary.js_fps.max, summary.js_fps.jank), (30.0, 60.0, 1));
        assert!((summary.js_fps.avg - 49.666).abs() < 0.01);
    }

    #[test]
    fn given_functions_across_samples_when_summarized_then_self_time_is_summed_and_ranked() {
        let summary = summarize(&[sample(60.0, &[("a", 1.0), ("b", 5.0)]), sample(60.0, &[("a", 6.0)])], 1);
        assert_eq!(summary.top, vec![FunctionTime { name: "a".into(), self_ms: 7.0 }]);
    }

    #[test]
    fn given_no_samples_when_summarized_then_every_stat_is_zero() {
        assert_eq!(summarize(&[], 5).js_fps, stat(&[]));
    }
}
