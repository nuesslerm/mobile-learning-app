use sea_orm::ActiveValue::Set;

use crate::domain::records as d;
use super::entities as e;

impl From<d::PerfRun> for e::perf_run::ActiveModel {
    fn from(r: d::PerfRun) -> Self {
        Self {
            id: Set(r.id),
            ci_run_id: Set(r.ci_run_id),
            job: Set(r.job),
            journey: Set(r.journey),
            platform: Set(r.platform),
            device: Set(r.device),
            skin: Set(r.skin),
            app_sha: Set(r.app_sha),
            boot_ms: Set(r.boot_ms),
            outcome: Set(r.outcome),
            recorded_at: Set(r.recorded_at),
            journey_version: Set(r.journey_version),
            source: Set(r.source),
            profile: Set(r.profile),
            build_id: Set(r.build_id),
        }
    }
}

impl From<e::perf_run::Model> for d::PerfRun {
    fn from(m: e::perf_run::Model) -> Self {
        Self {
            id: m.id,
            ci_run_id: m.ci_run_id,
            job: m.job,
            journey: m.journey,
            platform: m.platform,
            device: m.device,
            skin: m.skin,
            app_sha: m.app_sha,
            boot_ms: m.boot_ms,
            outcome: m.outcome,
            recorded_at: m.recorded_at,
            journey_version: m.journey_version,
            source: m.source,
            profile: m.profile,
            build_id: m.build_id,
        }
    }
}

impl From<d::FrameSeries> for e::perf_frames::ActiveModel {
    fn from(r: d::FrameSeries) -> Self {
        Self {
            perf_run_id: Set(r.perf_run_id),
            frames: Set(r.frames),
            janky_frames: Set(r.janky_frames),
            janky_pct: Set(r.janky_pct),
            p50_ms: Set(r.p50_ms),
            p95_ms: Set(r.p95_ms),
            p99_ms: Set(r.p99_ms),
            loop_growth_bytes: Set(r.loop_growth_bytes),
            metrics_json: Set(serde_json::to_string(&r.metrics).unwrap_or_else(|_| "[]".into())),
            memory_json: Set(r.memory_json),
        }
    }
}

impl From<e::perf_frames::Model> for d::FrameSeries {
    fn from(m: e::perf_frames::Model) -> Self {
        Self {
            perf_run_id: m.perf_run_id,
            frames: m.frames,
            janky_frames: m.janky_frames,
            janky_pct: m.janky_pct,
            p50_ms: m.p50_ms,
            p95_ms: m.p95_ms,
            p99_ms: m.p99_ms,
            loop_growth_bytes: m.loop_growth_bytes,
            metrics: serde_json::from_str(&m.metrics_json).unwrap_or_default(),
            memory_json: m.memory_json,
        }
    }
}

impl From<d::ProfileSample> for e::perf_profile::ActiveModel {
    fn from(r: d::ProfileSample) -> Self {
        Self {
            perf_run_id: Set(r.perf_run_id),
            screen: Set(r.screen),
            interaction: Set(r.interaction),
            component: Set(r.component),
            commits: Set(r.commits),
            renders: Set(r.renders),
            actual_ms: Set(r.actual_ms),
            max_commits: Set(r.max_commits),
        }
    }
}

impl From<e::perf_profile::Model> for d::ProfileSample {
    fn from(m: e::perf_profile::Model) -> Self {
        Self {
            perf_run_id: m.perf_run_id,
            screen: m.screen,
            interaction: m.interaction,
            component: m.component,
            commits: m.commits,
            renders: m.renders,
            actual_ms: m.actual_ms,
            max_commits: m.max_commits,
        }
    }
}

impl From<d::ResourceSummary> for e::perf_resources::ActiveModel {
    fn from(r: d::ResourceSummary) -> Self {
        Self {
            perf_run_id: Set(r.perf_run_id),
            guest_ram_mb: Set(r.guest_ram_mb),
            cores: Set(r.cores),
            cpu_avg: Set(r.cpu_avg),
            cpu_p95: Set(r.cpu_p95),
            cpu_max: Set(r.cpu_max),
            cpu_seconds: Set(r.cpu_seconds),
            mem_avg_mb: Set(r.mem_avg_mb),
            mem_peak_mb: Set(r.mem_peak_mb),
            swap_peak_mb: Set(r.swap_peak_mb),
        }
    }
}

impl From<e::perf_resources::Model> for d::ResourceSummary {
    fn from(m: e::perf_resources::Model) -> Self {
        Self {
            perf_run_id: m.perf_run_id,
            guest_ram_mb: m.guest_ram_mb,
            cores: m.cores,
            cpu_avg: m.cpu_avg,
            cpu_p95: m.cpu_p95,
            cpu_max: m.cpu_max,
            cpu_seconds: m.cpu_seconds,
            mem_avg_mb: m.mem_avg_mb,
            mem_peak_mb: m.mem_peak_mb,
            swap_peak_mb: m.swap_peak_mb,
        }
    }
}

impl From<d::Span> for e::perf_span::ActiveModel {
    fn from(r: d::Span) -> Self {
        Self {
            perf_run_id: Set(r.perf_run_id),
            span_id: Set(r.span_id),
            parent_id: Set(r.parent_id),
            name: Set(r.name),
            kind: Set(r.kind),
            start_ms: Set(r.start_ms),
            duration_ms: Set(r.duration_ms),
            attrs_json: Set(r.attrs_json),
        }
    }
}

impl From<e::perf_span::Model> for d::Span {
    fn from(m: e::perf_span::Model) -> Self {
        Self {
            perf_run_id: m.perf_run_id,
            span_id: m.span_id,
            parent_id: m.parent_id,
            name: m.name,
            kind: m.kind,
            start_ms: m.start_ms,
            duration_ms: m.duration_ms,
            attrs_json: m.attrs_json,
        }
    }
}

impl From<d::Regression> for e::perf_regression::ActiveModel {
    fn from(r: d::Regression) -> Self {
        Self {
            perf_run_id: Set(r.perf_run_id),
            metric: Set(r.metric),
            baseline_perf_run_id: Set(r.baseline_perf_run_id),
            baseline: Set(r.baseline),
            value: Set(r.value),
            delta_pct: Set(r.delta_pct),
            verdict: Set(r.verdict),
        }
    }
}

impl From<e::perf_regression::Model> for d::Regression {
    fn from(m: e::perf_regression::Model) -> Self {
        Self {
            perf_run_id: m.perf_run_id,
            metric: m.metric,
            baseline_perf_run_id: m.baseline_perf_run_id,
            baseline: m.baseline,
            value: m.value,
            delta_pct: m.delta_pct,
            verdict: m.verdict,
        }
    }
}
