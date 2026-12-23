use sea_orm::ActiveValue::Set;

use crate::domain::records as d;
use super::entities as e;

impl From<d::CiRun> for e::ci_run::ActiveModel {
    fn from(r: d::CiRun) -> Self {
        Self {
            run_id: Set(r.run_id),
            workflow: Set(r.workflow),
            wall_s: Set(r.wall_s),
            runner_s: Set(r.runner_s),
            peak_jobs: Set(r.peak_jobs),
            avg_jobs: Set(r.avg_jobs),
            queue_s_total: Set(r.queue_s_total),
            queue_s_max: Set(r.queue_s_max),
            jobs: Set(r.jobs),
            critical_path_job: Set(r.critical_path_job),
            critical_path_s: Set(r.critical_path_s),
            parallel_efficiency: Set(r.parallel_efficiency),
            baseline_run_id: Set(r.baseline_run_id),
            suggestion: Set(r.suggestion),
        }
    }
}

impl From<e::ci_run::Model> for d::CiRun {
    fn from(m: e::ci_run::Model) -> Self {
        Self {
            run_id: m.run_id,
            workflow: m.workflow,
            wall_s: m.wall_s,
            runner_s: m.runner_s,
            peak_jobs: m.peak_jobs,
            avg_jobs: m.avg_jobs,
            queue_s_total: m.queue_s_total,
            queue_s_max: m.queue_s_max,
            jobs: m.jobs,
            critical_path_job: m.critical_path_job,
            critical_path_s: m.critical_path_s,
            parallel_efficiency: m.parallel_efficiency,
            baseline_run_id: m.baseline_run_id,
            suggestion: m.suggestion,
        }
    }
}

impl From<d::CiJob> for e::ci_job::ActiveModel {
    fn from(r: d::CiJob) -> Self {
        Self {
            run_id: Set(r.run_id),
            area: Set(r.area),
            job: Set(r.job),
            sha: Set(r.sha),
            ts: Set(r.ts),
            kind: Set(r.kind),
            secs: Set(r.secs),
            queued: Set(r.queued),
            conclusion: Set(r.conclusion),
            started: Set(r.started),
            group_key: Set(r.group_key),
            step: Set(r.step),
            excerpt: Set(r.excerpt),
            queued_s: Set(r.queued_s),
            runner: Set(r.runner),
            workflow: Set(r.workflow),
            cores: Set(r.cores),
            samples: Set(r.samples),
            cpu_avg: Set(r.cpu_avg),
            cpu_p95: Set(r.cpu_p95),
            cpu_max: Set(r.cpu_max),
            iowait_avg: Set(r.iowait_avg),
            mem_avg_mb: Set(r.mem_avg_mb),
            mem_peak_mb: Set(r.mem_peak_mb),
            mem_total_mb: Set(r.mem_total_mb),
            swap_peak_mb: Set(r.swap_peak_mb),
            load1_max: Set(r.load1_max),
            psi_cpu_max: Set(r.psi_cpu_max),
            psi_mem_max: Set(r.psi_mem_max),
            psi_io_max: Set(r.psi_io_max),
            read_mb: Set(r.read_mb),
            write_mb: Set(r.write_mb),
            duration_s: Set(r.duration_s),
            idle_s: Set(r.idle_s),
            saturated_s: Set(r.saturated_s),
        }
    }
}

impl From<e::ci_job::Model> for d::CiJob {
    fn from(m: e::ci_job::Model) -> Self {
        Self {
            run_id: m.run_id,
            area: m.area,
            job: m.job,
            sha: m.sha,
            ts: m.ts,
            kind: m.kind,
            secs: m.secs,
            queued: m.queued,
            conclusion: m.conclusion,
            started: m.started,
            group_key: m.group_key,
            step: m.step,
            excerpt: m.excerpt,
            queued_s: m.queued_s,
            runner: m.runner,
            workflow: m.workflow,
            cores: m.cores,
            samples: m.samples,
            cpu_avg: m.cpu_avg,
            cpu_p95: m.cpu_p95,
            cpu_max: m.cpu_max,
            iowait_avg: m.iowait_avg,
            mem_avg_mb: m.mem_avg_mb,
            mem_peak_mb: m.mem_peak_mb,
            mem_total_mb: m.mem_total_mb,
            swap_peak_mb: m.swap_peak_mb,
            load1_max: m.load1_max,
            psi_cpu_max: m.psi_cpu_max,
            psi_mem_max: m.psi_mem_max,
            psi_io_max: m.psi_io_max,
            read_mb: m.read_mb,
            write_mb: m.write_mb,
            duration_s: m.duration_s,
            idle_s: m.idle_s,
            saturated_s: m.saturated_s,
        }
    }
}

impl From<d::CiStep> for e::ci_step::ActiveModel {
    fn from(r: d::CiStep) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            step_no: Set(r.step_no),
            step: Set(r.step),
            started: Set(r.started),
            completed: Set(r.completed),
            duration_s: Set(r.duration_s),
            conclusion: Set(r.conclusion),
            idle_s: Set(r.idle_s),
            saturated_s: Set(r.saturated_s),
            iowait_avg: Set(r.iowait_avg),
        }
    }
}

impl From<e::ci_step::Model> for d::CiStep {
    fn from(m: e::ci_step::Model) -> Self {
        Self {
            run_id: m.run_id,
            job: m.job,
            step_no: m.step_no,
            step: m.step,
            started: m.started,
            completed: m.completed,
            duration_s: m.duration_s,
            conclusion: m.conclusion,
            idle_s: m.idle_s,
            saturated_s: m.saturated_s,
            iowait_avg: m.iowait_avg,
        }
    }
}

impl From<d::CiCommand> for e::ci_command::ActiveModel {
    fn from(r: d::CiCommand) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            step_no: Set(r.step_no),
            seq: Set(r.seq),
            parent_step: Set(r.parent_step),
            command: Set(r.command),
            category: Set(r.category),
            subcategory: Set(r.subcategory),
            source: Set(r.source),
            started_ms: Set(r.started_ms),
            ended_ms: Set(r.ended_ms),
            duration_ms: Set(r.duration_ms),
            outcome: Set(r.outcome),
        }
    }
}

impl From<e::ci_command::Model> for d::CiCommand {
    fn from(m: e::ci_command::Model) -> Self {
        Self {
            run_id: m.run_id,
            job: m.job,
            step_no: m.step_no,
            seq: m.seq,
            parent_step: m.parent_step,
            command: m.command,
            category: m.category,
            subcategory: m.subcategory,
            source: m.source,
            started_ms: m.started_ms,
            ended_ms: m.ended_ms,
            duration_ms: m.duration_ms,
            outcome: m.outcome,
        }
    }
}

impl From<d::CiTask> for e::ci_task::ActiveModel {
    fn from(r: d::CiTask) -> Self {
        Self {
            run_id: Set(r.run_id),
            area: Set(r.area),
            task: Set(r.task),
            hash: Set(r.hash),
            sha: Set(r.sha),
            ts: Set(r.ts),
            job: Set(r.job),
            outcome: Set(r.outcome),
            ms: Set(r.ms),
            passed: Set(r.passed),
            started_ms: Set(r.started_ms),
            ended_ms: Set(r.ended_ms),
            cpu_s: Set(r.cpu_s),
            workflow: Set(r.workflow),
            gh_job: Set(r.gh_job),
            cache_stage: Set(r.cache_stage),
            attempt: Set(r.attempt),
            restored_key: Set(r.restored_key),
            dir_has_hash: Set(r.dir_has_hash),
            db_has_hash: Set(r.db_has_hash),
            miss_reason: Set(r.miss_reason),
            miss_detail: Set(r.miss_detail),
            cores_used: Set(r.cores_used),
            concurrent: Set(r.concurrent),
            cpu_avg: Set(r.cpu_avg),
            mem_peak_mb: Set(r.mem_peak_mb),
            shard: Set(r.shard),
        }
    }
}

impl From<e::ci_task::Model> for d::CiTask {
    fn from(m: e::ci_task::Model) -> Self {
        Self {
            run_id: m.run_id,
            area: m.area,
            task: m.task,
            hash: m.hash,
            sha: m.sha,
            ts: m.ts,
            job: m.job,
            outcome: m.outcome,
            ms: m.ms,
            passed: m.passed,
            started_ms: m.started_ms,
            ended_ms: m.ended_ms,
            cpu_s: m.cpu_s,
            workflow: m.workflow,
            gh_job: m.gh_job,
            cache_stage: m.cache_stage,
            attempt: m.attempt,
            restored_key: m.restored_key,
            dir_has_hash: m.dir_has_hash,
            db_has_hash: m.db_has_hash,
            miss_reason: m.miss_reason,
            miss_detail: m.miss_detail,
            cores_used: m.cores_used,
            concurrent: m.concurrent,
            cpu_avg: m.cpu_avg,
            mem_peak_mb: m.mem_peak_mb,
            shard: m.shard,
        }
    }
}

impl From<d::CiCacheEvent> for e::ci_cache_event::ActiveModel {
    fn from(r: d::CiCacheEvent) -> Self {
        Self {
            run_id: Set(r.run_id),
            ts: Set(r.ts),
            attempt: Set(r.attempt),
            workflow: Set(r.workflow),
            job: Set(r.job),
            stage: Set(r.stage),
            shard: Set(r.shard),
            layer: Set(r.layer),
            phase: Set(r.phase),
            key_requested: Set(r.key_requested),
            key_matched: Set(r.key_matched),
            match_kind: Set(r.match_kind),
            size_bytes: Set(r.size_bytes),
            duration_ms: Set(r.duration_ms),
            outcome: Set(r.outcome),
            reason: Set(r.reason),
            entries: Set(r.entries),
            db_rows: Set(r.db_rows),
            wal_bytes: Set(r.wal_bytes),
        }
    }
}

impl From<e::ci_cache_event::Model> for d::CiCacheEvent {
    fn from(m: e::ci_cache_event::Model) -> Self {
        Self {
            run_id: m.run_id,
            ts: m.ts,
            attempt: m.attempt,
            workflow: m.workflow,
            job: m.job,
            stage: m.stage,
            shard: m.shard,
            layer: m.layer,
            phase: m.phase,
            key_requested: m.key_requested,
            key_matched: m.key_matched,
            match_kind: m.match_kind,
            size_bytes: m.size_bytes,
            duration_ms: m.duration_ms,
            outcome: m.outcome,
            reason: m.reason,
            entries: m.entries,
            db_rows: m.db_rows,
            wal_bytes: m.wal_bytes,
        }
    }
}

impl From<d::CiUnit> for e::ci_unit::ActiveModel {
    fn from(r: d::CiUnit) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            stage: Set(r.stage),
            unit: Set(r.unit),
            started_ms: Set(r.started_ms),
            ended_ms: Set(r.ended_ms),
            ms: Set(r.ms),
            outcome: Set(r.outcome),
        }
    }
}

impl From<e::ci_unit::Model> for d::CiUnit {
    fn from(m: e::ci_unit::Model) -> Self {
        Self {
            run_id: m.run_id,
            job: m.job,
            stage: m.stage,
            unit: m.unit,
            started_ms: m.started_ms,
            ended_ms: m.ended_ms,
            ms: m.ms,
            outcome: m.outcome,
        }
    }
}

impl From<d::CiTest> for e::ci_test::ActiveModel {
    fn from(r: d::CiTest) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            stage: Set(r.stage),
            unit: Set(r.unit),
            suite: Set(r.suite),
            test: Set(r.test),
            ms: Set(r.ms),
            outcome: Set(r.outcome),
            basis: Set(r.basis),
            failure: Set(r.failure),
            location: Set(r.location),
            stack: Set(r.stack),
        }
    }
}

impl From<e::ci_test::Model> for d::CiTest {
    fn from(m: e::ci_test::Model) -> Self {
        Self {
            run_id: m.run_id,
            job: m.job,
            stage: m.stage,
            unit: m.unit,
            suite: m.suite,
            test: m.test,
            ms: m.ms,
            outcome: m.outcome,
            basis: m.basis,
            failure: m.failure,
            location: m.location,
            stack: m.stack,
        }
    }
}

impl From<d::CiConcurrency> for e::ci_concurrency::ActiveModel {
    fn from(r: d::CiConcurrency) -> Self {
        Self {
            run_id: Set(r.run_id),
            phase: Set(r.phase),
            ts: Set(r.ts),
            workflow: Set(r.workflow),
            busy: Set(r.busy),
            queued: Set(r.queued),
            runs_active: Set(r.runs_active),
            cap: Set(r.cap),
            headroom: Set(r.headroom),
        }
    }
}

impl From<e::ci_concurrency::Model> for d::CiConcurrency {
    fn from(m: e::ci_concurrency::Model) -> Self {
        Self {
            run_id: m.run_id,
            phase: m.phase,
            ts: m.ts,
            workflow: m.workflow,
            busy: m.busy,
            queued: m.queued,
            runs_active: m.runs_active,
            cap: m.cap,
            headroom: m.headroom,
        }
    }
}

impl From<d::CiTestStep> for e::ci_test_step::ActiveModel {
    fn from(r: d::CiTestStep) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            stage: Set(r.stage),
            unit: Set(r.unit),
            suite: Set(r.suite),
            test: Set(r.test),
            idx: Set(r.idx),
            name: Set(r.name),
            t0_ms: Set(r.t0_ms),
            ms: Set(r.ms),
            outcome: Set(r.outcome),
        }
    }
}

impl From<e::ci_test_step::Model> for d::CiTestStep {
    fn from(m: e::ci_test_step::Model) -> Self {
        Self { run_id: m.run_id, job: m.job, stage: m.stage, unit: m.unit, suite: m.suite, test: m.test, idx: m.idx, name: m.name, t0_ms: m.t0_ms, ms: m.ms, outcome: m.outcome }
    }
}

impl From<d::CiTestTotal> for e::ci_test_total::ActiveModel {
    fn from(r: d::CiTestTotal) -> Self {
        Self {
            run_id: Set(r.run_id),
            job: Set(r.job),
            stage: Set(r.stage),
            unit: Set(r.unit),
            suite: Set(r.suite),
            passed: Set(r.passed),
            failed: Set(r.failed),
            skipped: Set(r.skipped),
            ms: Set(r.ms),
        }
    }
}

impl From<e::ci_test_total::Model> for d::CiTestTotal {
    fn from(m: e::ci_test_total::Model) -> Self {
        Self { run_id: m.run_id, job: m.job, stage: m.stage, unit: m.unit, suite: m.suite, passed: m.passed, failed: m.failed, skipped: m.skipped, ms: m.ms }
    }
}
