use crate::infrastructure::{ci_comment::{cell, frame_line_chart, text}, ci_trend::Sealed};
use serde_json::Value;
use std::path::Path;
use wf_bucket::{ci_db::{self, Connection}, frame_history};

const TREND: &str = "
WITH recent AS (
  SELECT *, ROW_NUMBER() OVER (
    PARTITION BY SOURCE, PLATFORM, PROFILE, JOURNEY, VERSION, METRIC ORDER BY RECORDED_AT DESC, RUN_KEY DESC
  ) AS RECENCY
  FROM APP_FRAME_METRICS WHERE JOURNEY = 'tamil-review'
    AND METRIC IN ('android.frameP95Ms', 'android.jankyPct', 'android.loopGrowthBytes', 'ios.captureGapP95Ms', 'ios.loopGrowthBytes')
)
SELECT SOURCE, PLATFORM, PROFILE, VERSION, METRIC, RECORDED_AT, SAMPLE_COUNT, MEDIAN, CI_RUN
FROM recent WHERE RECENCY <= 12 ORDER BY SOURCE ASC, RECORDED_AT DESC, RUN_KEY DESC, METRIC LIMIT 240";

fn title(metric: &str) -> (&str, &str, f64) {
    match metric {
        "android.frameP95Ms" => ("Android frame time p95", "ms", 1.0),
        "android.jankyPct" => ("Android janky frames", "%", 1.0),
        "ios.captureGapP95Ms" => ("iOS recording gap p95", "ms", 1.0),
        _ => ("Memory change after five Review cycles", "MiB", 1.0 / 1_048_576.0),
    }
}

fn render(rows: &[Value], run: &str, job_url: &str) -> String {
    let mut out = String::from("\n### App performance · Tamil Review\n\n");
    if !rows.iter().any(|r| r["CI_RUN"] == run) {
        out.push_str(&format!("No redroid measurements for this run. [Benchmark job]({job_url})\n\n"));
    }
    if rows.is_empty() {
        return out;
    }
    out.push_str("| Measurement | Source / profile | Latest median | Δ vs prior | Samples |\n|---|---|---:|---:|---:|\n");
    let mut seen = std::collections::BTreeSet::new();
    let mut charts = [String::new(), String::new()];
    for row in rows {
        let metric = text(row, "METRIC");
        let key = (text(row, "SOURCE"), text(row, "PROFILE"), metric.clone(), text(row, "PLATFORM"));
        if !seen.insert(key.clone()) {
            continue;
        }
        let matching: Vec<_> = rows.iter().filter(|r| r["SOURCE"] == key.0 && r["PROFILE"] == key.1 && r["METRIC"] == key.2 && r["PLATFORM"] == key.3 && r["VERSION"] == row["VERSION"]).collect();
        let (label, unit, scale) = title(&metric);
        let value = row["MEDIAN"].as_f64().unwrap_or_default() * scale;
        let delta = matching.get(1).and_then(|r| r["MEDIAN"].as_f64()).map_or("—".into(), |prior| {
            let change = value - prior * scale;
            if change.abs() < 0.005 { format!("0.00 {unit}") } else { format!("{change:+.2} {unit}") }
        });
        let current = if row["CI_RUN"] == run { " · this run" } else { "" };
        out.push_str(&format!("| {label} | {} · {}{current} | {value:.2} {unit} | {delta} | {} |\n", key.0, cell(&key.1), row["SAMPLE_COUNT"]));
        let chart = usize::from(metric.ends_with("loopGrowthBytes"));
        if charts[chart].is_empty() && matching.len() >= 2 && !metric.ends_with("jankyPct") {
            let values: Vec<_> = matching.iter().rev().filter_map(|r| r["MEDIAN"].as_f64().map(|n| n * scale)).collect();
            let labels: Vec<_> = matching.iter().rev().enumerate().map(|(index, point)| {
                let date = point["RECORDED_AT"].as_str().and_then(|s| s.get(5..10)).filter(|s| s.bytes().all(|b| b.is_ascii_digit() || b == b'-')).unwrap_or("run");
                format!("{date} ({})", index + 1)
            }).collect();
            let caption = format!("{} · {}", key.0, cell(&key.1));
            charts[chart] = format!("\n**{caption}**\n{}", frame_line_chart(label, unit, &labels, &values));
        }
    }
    out.push_str("\nEach point is a run median, oldest to newest. Comparisons use the same source, profile, and journey version.\n");
    for chart in charts {
        out.push_str(&chart);
    }
    out
}

pub(super) fn section(sealed: Option<&Sealed>, ledgers: Option<&Path>, run: &str, job_url: &str) -> String {
    let rows = (|| {
        let conn = Connection::open_in_memory().ok()?;
        frame_history::ensure(&conn).ok()?;
        if let Some(history) = sealed.and_then(|history| history.conn().ok()) {
            if let Some(path) = history.path() {
                let _ = frame_history::copy(&conn, Path::new(path), false);
            }
        }
        if let Some(path) = ledgers.map(|dir| dir.join("ci-db-redroid-performance/rows.sqlite")).filter(|p| p.is_file()) {
            let _ = frame_history::copy(&conn, &path, false);
        }
        ci_db::query(&conn, TREND).ok()
    })().unwrap_or_default();
    render(&rows, run, job_url)
}
