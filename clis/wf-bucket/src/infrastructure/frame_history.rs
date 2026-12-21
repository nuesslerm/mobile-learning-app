//! The measurement history of the app (frames, memory, render profile) kept in `perf-store`: this module maps the benchmark's JSON report onto its records and
//! gives the synchronous callers of `wf` one blocking door to the async port.
use super::ci_db;
pub use perf_store::application::ports::{FrameQuery, MetricPoint, PerfReport, ProfilePoint, SeriesCount};
pub use perf_store::application::report::{self as report_model, BaselineChoice, JourneyReport, ReportRequest};
pub use perf_store::domain::records::{FrameSeries, MetricSeries, PerfRun, ProfileSample, Regression};
use perf_store::application::ports::StoreError;
use perf_store::application::store::PerfStore;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The one local database of every measurement: the span receiver of `wf --performance` and the frame history write the same file.
pub const DATABASE: &str = "clis/app-bench/history.sqlite";

/// The database a reader of the committed history opens (the dashboard): `WF_PERFORMANCE_DB` when it names a file, else the one in the repository.
/// Unlike [`database_path`] it is the same file in a hosted job.
pub fn committed_database() -> PathBuf {
    std::env::var_os("WF_PERFORMANCE_DB").filter(|p| !p.is_empty() && p != "off").map(PathBuf::from)
        .unwrap_or_else(|| wf_kit::root::repo_root().join(DATABASE))
}

pub fn database_path() -> Option<PathBuf> {
    if std::env::var("WF_PERFORMANCE_DB").as_deref() == Ok("off") {
        return None;
    }
    if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        return ci_db::local_path();
    }
    if let Some(path) = std::env::var_os("WF_PERFORMANCE_DB").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    Some(wf_kit::root::repo_root().join(DATABASE))
}

fn failed(error: StoreError) -> String {
    error.to_string()
}

/// Runs `job` against the store of the file at `path` (made, with its tables, when absent) on its own current-thread runtime and closes it again.
fn with_store<T>(path: &Path, job: impl AsyncFnOnce(&dyn PerfStore) -> Result<T, StoreError>) -> Result<T, String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let store = perf_store::open(path).await.map_err(failed)?;
        let out = job(&*store).await.map_err(failed);
        store.close().await.map_err(failed)?;
        out
    })
}

/// Makes the store's tables in the file at `path`.
pub fn migrate(path: &Path) -> Result<(), String> {
    with_store(path, async |_| Ok(()))
}

/// Drops every run recorded before `cutoff_s` (epoch seconds) with its frames, profile, resources, spans and regressions.
pub fn prune_before(path: &Path, cutoff_s: i64) -> Result<(), String> {
    with_store(path, async |store| store.prune_before(cutoff_s).await)
}

/// Seconds since the epoch of an ISO timestamp (`2026-12-03T19:30:00Z`; a fraction or offset is ignored).
pub fn epoch(iso: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| iso.get(range).and_then(|s| s.parse::<i64>().ok());
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13).unwrap_or(0), number(14..16).unwrap_or(0), number(17..19).unwrap_or(0));
    let shifted = year - i64::from(month <= 2);
    let era = shifted.div_euclid(400);
    let year_of_era = shifted - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some((era * 146_097 + day_of_era - 719_468) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The ISO timestamp (`2026-12-03T19:30:00Z`) of seconds since the epoch.
pub fn iso(epoch: i64) -> String {
    let (days, seconds) = (epoch.div_euclid(86_400), epoch.rem_euclid(86_400));
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", seconds / 3600, seconds % 3600 / 60, seconds % 60)
}

/// The report of a frame benchmark as the store's records; the typed frame fields are lifted from the platform's own metric names (0 where it has none).
pub fn report_of(report: &Value, ci_run: Option<&str>, profile: Option<&str>) -> Result<PerfReport, String> {
    let field = |value: &Value, key: &str| value[key].as_str().filter(|s| !s.is_empty()).ok_or_else(|| format!("frame report is missing {key}")).map(str::to_owned);
    if report["ok"] == false {
        return Err("failed benchmark reports have no measurements".into());
    }
    let env = &report["env"];
    let sha = field(report, "commit")?;
    let timestamp = field(report, "recordedAt")?;
    let recorded_at = epoch(&timestamp).ok_or("frame report has an unreadable recordedAt")?;
    let platform = field(env, "platform")?;
    let journey = field(env, "journey")?;
    let version = env["journeyVersion"].as_i64().filter(|&v| v > 0).ok_or("frame report is missing journeyVersion")?;
    let source = if ci_run.is_some() { "ci" } else { "local" };
    let device = field(env, "device")?;
    let profile = profile.or_else(|| env["profile"].as_str()).unwrap_or(&device).to_owned();
    let build_id = env["url"].as_str().and_then(|url| url.split_once("/group/"))
        .and_then(|(_, path)| path.split(['/', '?', '#']).next())
        .filter(|id| id.len() == 36 && id.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-'))
        .map(str::to_owned);
    let id = format!("{source}/{}/{platform}/{profile}/{journey}/{timestamp}/{sha}", ci_run.unwrap_or(""));
    let measured = report["metrics"].as_object().filter(|m| !m.is_empty()).ok_or("frame report has no metrics")?;
    let mut metrics = Vec::new();
    for (name, metric) in measured {
        let samples: Vec<f64> = metric["values"].as_array().filter(|v| !v.is_empty() && v.iter().all(Value::is_number))
            .ok_or_else(|| format!("{name} has no numeric samples"))?.iter().filter_map(Value::as_f64).collect();
        let bound = |key| metric[key].as_f64().filter(|n| n.is_finite()).ok_or_else(|| format!("{name} is missing {key}"));
        metrics.push(MetricSeries { name: name.clone(), unit: field(metric, "unit")?, median: bound("median")?, min: bound("min")?, max: bound("max")?, samples });
    }
    let median = |name: &str| metrics.iter().find(|m| m.name == name).map(|m| m.median);
    let (frames_name, janky_name, p95_name, p99_name) = if platform == "ios" {
        ("ios.capturedFrames", "ios.hitches", "ios.captureGapP95Ms", "ios.worstHitchMs")
    } else {
        ("android.frames", "android.jankyFrames", "android.frameP95Ms", "android.frameP99Ms")
    };
    let prefix = if platform == "ios" { "ios" } else { "android" };
    let frames = median(frames_name).unwrap_or(0.0);
    let janky_pct = median(&format!("{prefix}.jankyPct")).unwrap_or(0.0);
    let memory_json = metrics.iter().any(|m| m.name.ends_with(".loopGrowthBytes")).then(|| report["memorySamplesBytes"].clone()).filter(Value::is_array).map(|m| m.to_string());
    let series = FrameSeries {
        perf_run_id: id.clone(),
        frames: frames as i64,
        janky_frames: median(janky_name).unwrap_or_else(|| (frames * janky_pct / 100.0).round()) as i64,
        janky_pct,
        p50_ms: median(&format!("{prefix}.frameP50Ms")).unwrap_or(0.0),
        p95_ms: median(p95_name).unwrap_or(0.0),
        p99_ms: median(p99_name).unwrap_or(0.0),
        loop_growth_bytes: median(&format!("{prefix}.loopGrowthBytes")).map(|b| b as i64),
        metrics,
        memory_json,
    };
    Ok(PerfReport {
        run: PerfRun {
            id,
            ci_run_id: ci_run.unwrap_or("").to_owned(),
            job: "app-bench".into(),
            journey,
            platform,
            device,
            skin: None,
            app_sha: sha,
            boot_ms: None,
            outcome: "passed".into(),
            recorded_at,
            journey_version: version,
            source: source.into(),
            profile,
            build_id,
        },
        frames: Some(series),
        profile: vec![],
        resources: None,
        spans: vec![],
    })
}

/// Records a benchmark report in the database at `path`; one already recorded is left as it is. Returns the metrics added.
pub fn import(path: &Path, report: &Value, ci_run: Option<&str>, profile: Option<&str>) -> Result<usize, String> {
    let report = report_of(report, ci_run, profile)?;
    write_new(path, std::slice::from_ref(&report)).map(|added| if added == 0 { 0 } else { report.frames.as_ref().map_or(0, |f| f.metrics.len()) })
}

/// Writes the reports whose run the database does not hold yet; returns how many it added.
pub fn write_new(path: &Path, reports: &[PerfReport]) -> Result<usize, String> {
    with_store(path, async |store| {
        let mut added = 0;
        for report in reports {
            if store.report(&report.run.id).await?.is_none() {
                store.write(report).await?;
                added += 1;
            }
        }
        Ok(added)
    })
}

/// Copies the runs of the database at `from` that `into` lacks (only the ones measured locally when `locals_only`); returns how many runs it copied.
pub fn copy(into: &Path, from: &Path, locals_only: bool) -> Result<usize, String> {
    let reports = with_store(from, async |store| store.reports(locals_only.then_some("local")).await)?;
    write_new(into, &reports)
}

/// The newest points of the frame metrics in the databases at `paths` (a missing one is skipped), newest first, without a run counted twice.
pub fn trend(paths: &[&Path], query: &FrameQuery) -> Result<Vec<MetricPoint>, String> {
    let mut points = Vec::new();
    for path in paths.iter().filter(|p| p.is_file()) {
        points.extend(with_store(path, async |store| store.metric_trend(query).await)?);
    }
    points.sort_by(|a, b| (b.run.recorded_at, &b.run.id).cmp(&(a.run.recorded_at, &a.run.id)));
    points.dedup_by(|a, b| a.run.id == b.run.id && a.metric.name == b.metric.name);
    if query.per_series > 0 && paths.len() > 1 {
        let mut kept = std::collections::HashMap::new();
        points.retain(|p| {
            let seen = kept.entry((p.run.source.clone(), p.run.platform.clone(), p.run.profile.clone(), p.run.journey.clone(), p.run.journey_version, p.metric.name.clone())).or_insert(0u64);
            *seen += 1;
            *seen <= query.per_series
        });
    }
    Ok(points)
}

pub fn report(path: &Path, run_id: &str) -> Result<Option<PerfReport>, String> {
    with_store(path, async |store| store.report(run_id).await)
}

/// Adds `samples` to the profile of `run`, a row with the same screen, interaction and component being replaced; the run is made when it is new.
pub fn merge_profile(path: &Path, run: PerfRun, samples: Vec<ProfileSample>) -> Result<(), String> {
    with_store(path, async |store| {
        let mut report = store.report(&run.id).await?.unwrap_or(PerfReport { run: run.clone(), frames: None, profile: vec![], resources: None, spans: vec![] });
        report.profile.retain(|old| !samples.iter().any(|new| (&new.screen, &new.interaction, &new.component) == (&old.screen, &old.interaction, &old.component)));
        report.profile.extend(samples.iter().cloned());
        store.write(&report).await
    })
}

/// Builds the reports `request` selects and stores the regressions they found, so the dashboard reads them.
pub fn build_reports(path: &Path, request: &ReportRequest) -> Result<Vec<JourneyReport>, String> {
    with_store(path, async |store| {
        let reports = report_model::build(store, request).await?;
        let found: Vec<Regression> = reports.iter().flat_map(|r| r.regressions.clone()).collect();
        store.write_regressions(&found).await?;
        Ok(reports)
    })
}

pub fn regressions(path: &Path, run_id: &str) -> Result<Vec<Regression>, String> {
    with_store(path, async |store| store.regressions(run_id).await)
}

pub fn profile_summaries(path: &Path, platform: &str, limit: u64) -> Result<Vec<ProfilePoint>, String> {
    with_store(path, async |store| store.profile_summaries(platform, limit).await)
}

pub fn series_counts(path: &Path) -> Result<Vec<SeriesCount>, String> {
    with_store(path, async |store| store.series_counts().await)
}

pub fn ci_run_ids(path: &Path, platform: &str) -> Result<Vec<String>, String> {
    with_store(path, async |store| store.ci_run_ids(platform).await)
}
