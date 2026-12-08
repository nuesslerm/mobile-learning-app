use super::ports::PerfReport;
use crate::domain::records::Regression;

/// The metrics a report is judged on, each as `(name, value)`; a missing measurement is left out.
fn metrics(report: &PerfReport) -> Vec<(&'static str, f64)> {
    let mut out = Vec::new();
    if let Some(f) = &report.frames {
        out.push(("frame_p95_ms", f.p95_ms));
        out.push(("frame_p99_ms", f.p99_ms));
        out.push(("janky_pct", f.janky_pct));
        if let Some(b) = f.loop_growth_bytes {
            out.push(("loop_growth_bytes", b as f64));
        }
    }
    if let Some(r) = &report.resources {
        if let Some(v) = r.mem_peak_mb {
            out.push(("mem_peak_mb", v));
        }
        if let Some(v) = r.cpu_seconds {
            out.push(("cpu_seconds", v));
        }
    }
    if !report.profile.is_empty() {
        out.push(("commits", report.profile.iter().map(|p| p.commits as f64).sum()));
    }
    out
}

/// The metrics that moved more than `threshold_pct` against the baseline; lower is better for every metric.
pub fn find_regressions(current: &PerfReport, baseline: &PerfReport, threshold_pct: f64) -> Vec<Regression> {
    let base = metrics(baseline);
    metrics(current)
        .into_iter()
        .filter_map(|(metric, value)| {
            let (_, before) = base.iter().find(|(name, _)| *name == metric)?;
            if *before == 0.0 {
                return None;
            }
            let delta_pct = (value - before) / before * 100.0;
            let verdict = if delta_pct > threshold_pct {
                "regressed"
            } else if delta_pct < -threshold_pct {
                "improved"
            } else {
                "same"
            };
            Some(Regression {
                perf_run_id: current.run.id.clone(),
                metric: metric.to_string(),
                baseline_perf_run_id: baseline.run.id.clone(),
                baseline: *before,
                value,
                delta_pct,
                verdict: verdict.to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::records::{FrameSeries, PerfRun};

    fn report(id: &str, p95: f64) -> PerfReport {
        PerfReport {
            run: PerfRun {
                id: id.into(),
                ci_run_id: "1".into(),
                job: "j".into(),
                journey: "j".into(),
                platform: "android".into(),
                device: "emu".into(),
                skin: None,
                app_sha: "abc".into(),
                boot_ms: None,
                outcome: "passed".into(),
                recorded_at: 0,
                journey_version: 1,
                source: "ci".into(),
                profile: "p".into(),
                build_id: None,
            },
            frames: Some(FrameSeries { perf_run_id: id.into(), frames: 100, janky_frames: 1, janky_pct: 1.0, p50_ms: 8.0, p95_ms: p95, p99_ms: p95, loop_growth_bytes: None, metrics: vec![], memory_json: None }),
            profile: vec![],
            resources: None,
            spans: vec![],
        }
    }

    #[test]
    fn given_a_slower_run_when_compared_then_the_frame_metrics_regress_and_the_rest_stay_the_same() {
        let found = find_regressions(&report("b", 20.0), &report("a", 10.0), 10.0);
        let p95 = found.iter().find(|r| r.metric == "frame_p95_ms").unwrap();
        assert_eq!(p95.verdict, "regressed");
        assert!((p95.delta_pct - 100.0).abs() < 1e-9);
        assert_eq!(found.iter().find(|r| r.metric == "janky_pct").unwrap().verdict, "same");
    }

    #[test]
    fn given_a_faster_run_when_compared_then_it_is_an_improvement() {
        let found = find_regressions(&report("b", 5.0), &report("a", 10.0), 10.0);
        assert_eq!(found.iter().find(|r| r.metric == "frame_p95_ms").unwrap().verdict, "improved");
    }
}
