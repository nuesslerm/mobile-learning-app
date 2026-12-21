//! `wf ci db runners`: the Runners page's files from a CI database file. The newest runs that kept sampler readings are read through `RunnerReport`,
//! `runners_page` turns them into documents, and each `<run>.json` is written before `index.json`, every file replaced atomically.
use super::ledger_store;
use crate::domain::runners_page::{self, LaneLimit, RunRows, Thresholds};
use ci_store::application::ports::StoreError;
use ci_store::application::ports_runners::RunnerRows;
use ci_store::application::store::CiStore;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub struct Options<'a> {
    /// How many sampled runs to export.
    pub runs: usize,
    pub generated_at: i64,
    pub thresholds: Thresholds,
    pub limit_of: &'a dyn Fn(&str) -> LaneLimit,
    /// The subject line of a commit, empty when it cannot be found.
    pub title_of: &'a dyn Fn(&str) -> String,
}

/// The newest `want` runs, by their latest job, that kept sampler readings; only numeric run ids, the only ones the page opens.
async fn newest_sampled(store: &dyn CiStore, want: usize) -> Result<Vec<(String, RunnerRows)>, StoreError> {
    let mut latest: BTreeMap<String, i64> = BTreeMap::new();
    for job in store.jobs(None).await? {
        if job.run_id.is_empty() || !job.run_id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let at = job.started.unwrap_or(job.ts);
        let seen = latest.entry(job.run_id).or_insert(at);
        *seen = (*seen).max(at);
    }
    let mut newest_first: Vec<(i64, String)> = latest.into_iter().map(|(run, at)| (at, run)).collect();
    newest_first.sort_by(|a, b| b.cmp(a));
    let mut out = Vec::new();
    for (_, run) in newest_first {
        if out.len() >= want {
            break;
        }
        if store.samples_of_run(&run).await?.is_empty() {
            continue;
        }
        let rows = store.runner_rows(&run).await?;
        out.push((run, rows));
    }
    Ok(out)
}

fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| format!("{}: {e}", path.display()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Writes the documents of the newest sampled runs of the database at `db` into `out` and says what it wrote.
pub fn export(db: &Path, out: &Path, options: &Options) -> Result<Value, String> {
    let read = ledger_store::with_store(db, async |store| newest_sampled(store, options.runs).await)?;
    let runs = read
        .into_iter()
        .map(|(run_id, rows)| {
            let title = (options.title_of)(&runners_page::sha_of(&rows));
            RunRows { run_id, title, rows }
        })
        .collect();
    let export = runners_page::export(runs, options.generated_at, options.thresholds, options.limit_of);
    std::fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    for doc in &export.runs {
        write_json(&out.join(format!("{}.json", doc.run.run_id)), doc)?;
    }
    write_json(&out.join("index.json"), &export.index)?;
    let runs: Vec<Value> = export.index.runs.iter().map(|r| json!({ "runId": r.run_id, "runners": r.runners, "budgetsOver": r.budgets_over, "budgetsTotal": r.budgets_total })).collect();
    Ok(json!({ "ok": true, "out": out.display().to_string(), "runs": runs }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ci_store::application::ports::CiReport;
    use ci_store::domain::records::{CiJob, CiSample, CiStep, CiTask, CiUnit};

    const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/runners-golden");
    const THRESHOLDS: Thresholds = Thresholds { idle_cpu_pct: 25.0, saturated_cpu_pct: 90.0, saturated_psi_pct: 20.0, sample_s: 5 };
    const GENERATED_AT: i64 = 1_797_800_000;

    fn limits(lane: &str) -> LaneLimit {
        match lane {
            "rust-flow" => LaneLimit { target_s: 300, ceiling_s: 600 },
            _ => LaneLimit { target_s: 300, ceiling_s: 300 },
        }
    }

    fn title(sha: &str) -> String {
        match sha.chars().next() {
            Some('a') => "Keep raw runner samples in the CI database".into(),
            Some('b') => "Export the Runners page from the CI database".into(),
            _ => String::new(),
        }
    }

    /// A job as the runner ran it: `steps` are (name, from, to) in seconds after the job started, and the CPU of each 5 s reading follows the step it falls in.
    struct Shape {
        name: &'static str,
        queued: i64,
        start: i64,
        secs: i64,
        conclusion: &'static str,
        steps: Vec<(&'static str, i64, i64)>,
        sampled: bool,
    }

    fn cpu_at(step: &str, i: i64) -> (f64, f64) {
        let wobble = (i * 7 % 11) as f64;
        match step {
            "rust-flow" | "node-checks" => (88.0 + wobble, 12.0 + wobble * 2.0),
            "Run ./.github/actions/setup-job" | "Run ./.github/actions/install-test-deps" | "pnpm install, beside runner preparation" => (10.0 + wobble, 1.5),
            _ => (40.0 + wobble, 4.0),
        }
    }

    struct Built {
        job: CiJob,
        steps: Vec<CiStep>,
        samples: Vec<CiSample>,
    }

    fn built(run: &str, sha: &str, shape: &Shape) -> Built {
        let at = |s: i64| shape.start + s;
        let mut samples = Vec::new();
        if shape.sampled {
            let (first, last) = (at(shape.steps[0].2), at(shape.steps.last().unwrap().1));
            for (i, t) in (first..last).step_by(5).enumerate() {
                let step = shape.steps.iter().find(|(_, from, to)| at(*from) <= t && t < at(*to)).map_or("", |s| s.0);
                let (cpu, psi) = cpu_at(step, i as i64);
                let io = if cpu < 25.0 { Some(22.0) } else { Some(1.5) };
                samples.push(CiSample {
                    run_id: run.into(), job: shape.name.into(), t, cpu, mem_used_mb: 1200.0 + 40.0 * i as f64, mem_total_mb: Some(15_983.0), iowait_pct: io, load1: Some(cpu / 25.0), swap_used_mb: Some(0.0),
                    psi_cpu: Some(psi), psi_mem: Some(0.0), psi_io: Some(if cpu < 25.0 { 24.5 } else { 2.0 }), procs_running: Some(1 + i as i64 % 5), read_kb: Some(2048), write_kb: Some(8192),
                });
            }
        }
        let level = |from: i64, to: i64, hit: &dyn Fn(&CiSample) -> bool| shape.sampled.then(|| 5.0 * samples.iter().filter(|s| from <= s.t && s.t < to && hit(s)).count() as f64);
        let idle = |s: &CiSample| s.cpu < THRESHOLDS.idle_cpu_pct;
        let saturated = |s: &CiSample| s.cpu > THRESHOLDS.saturated_cpu_pct || s.psi_cpu.is_some_and(|p| p > THRESHOLDS.saturated_psi_pct);
        let steps = shape
            .steps
            .iter()
            .enumerate()
            .map(|(i, (name, from, to))| {
                let inside: Vec<&CiSample> = samples.iter().filter(|s| at(*from) <= s.t && s.t < at(*to)).collect();
                let failed = *name == "node-checks" && shape.conclusion == "failure";
                CiStep {
                    run_id: run.into(), job: shape.name.into(), step_no: i as i64 + 1, step: Some(name.to_string()), started: Some(at(*from)), completed: Some(at(*to)), duration_s: Some((to - from) as f64),
                    conclusion: Some(if failed { "failure" } else { "success" }.into()), idle_s: level(at(*from), at(*to), &idle), saturated_s: level(at(*from), at(*to), &saturated),
                    iowait_avg: (!inside.is_empty()).then(|| (inside.iter().filter_map(|s| s.iowait_pct).sum::<f64>() * 10.0 / inside.len() as f64).round() / 10.0),
                }
            })
            .collect();
        let cpu: Vec<f64> = samples.iter().map(|s| s.cpu).collect();
        let mut sorted = cpu.clone();
        sorted.sort_by(f64::total_cmp);
        let sampled = |v: f64| shape.sampled.then_some(v);
        let job = CiJob {
            run_id: run.into(), area: String::new(), job: shape.name.into(), sha: sha.into(), ts: shape.start, kind: String::new(), secs: shape.secs, queued: 0, conclusion: Some(shape.conclusion.into()),
            started: (shape.conclusion != "skipped").then_some(shape.start), group_key: None, step: None, excerpt: None, queued_s: Some(shape.queued), runner: Some(format!("GitHub Actions 10001{}", shape.start % 1000)),
            workflow: Some("ci-compiled-graph".into()), cores: shape.sampled.then_some(4), samples: shape.sampled.then_some(samples.len() as i64),
            cpu_avg: (!cpu.is_empty()).then(|| (cpu.iter().sum::<f64>() * 10.0 / cpu.len() as f64).round() / 10.0), cpu_p95: sorted.get(sorted.len() * 95 / 100).copied(), cpu_max: sorted.last().copied(),
            iowait_avg: sampled(8.4), mem_avg_mb: None, mem_peak_mb: samples.iter().map(|s| s.mem_used_mb).reduce(f64::max), mem_total_mb: sampled(15_983.0), swap_peak_mb: sampled(0.0),
            load1_max: samples.iter().filter_map(|s| s.load1).reduce(f64::max), psi_cpu_max: samples.iter().filter_map(|s| s.psi_cpu).reduce(f64::max), psi_mem_max: None, psi_io_max: None,
            read_mb: sampled(2.0 * samples.len() as f64), write_mb: sampled(8.0 * samples.len() as f64), duration_s: samples.first().zip(samples.last()).map(|(a, b)| (b.t - a.t + 5) as f64),
            idle_s: level(i64::MIN, i64::MAX, &idle), saturated_s: level(i64::MIN, i64::MAX, &saturated),
        };
        Built { job, steps, samples }
    }

    fn lane_steps(lane: &'static str, test: (i64, i64)) -> Vec<(&'static str, i64, i64)> {
        vec![
            ("Set up job", 0, 2),
            ("Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262", 2, 7),
            ("Run ./.github/actions/setup-job", 7, 40),
            ("Run ./.github/actions/install-test-deps", 40, 55),
            (lane, test.0, test.1),
            ("Run ./.github/actions/hosted-stats", test.1, test.1 + 2),
            ("Post Run ./.github/actions/install-test-deps", test.1 + 2, test.1 + 3),
            ("Complete job", test.1 + 3, test.1 + 3),
        ]
    }

    /// One push's run and its readings: the setup job, two rust-flow shards, node-checks, a skipped browser lane and the gate; `slow` makes the second shard slower
    /// and node-checks fail.
    fn run_rows(run: &str, sha: &str, base: i64, slow: bool) -> (CiReport, Vec<CiSample>) {
        let shard_two = if slow { 150 } else { 110 };
        let shapes = [
            Shape {
                name: "setup", queued: 40, start: base + 40, secs: 80, conclusion: "success", sampled: true,
                steps: vec![
                    ("Set up job", 0, 2),
                    ("Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262", 2, 9),
                    ("Run pnpm/action-setup@b906affcce14559ad1aafd4ab0e942779e9f58b1", 9, 10),
                    ("pnpm install, beside runner preparation", 10, 25),
                    ("Run ./.github/actions/setup-job", 25, 45),
                    ("The affected lanes, the test plan and the shards per lane", 45, 75),
                    ("Post Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262", 75, 76),
                    ("Complete job", 76, 76),
                ],
            },
            Shape { name: "rust-flow 1/2", queued: 3, start: base + 123, secs: 125, conclusion: "success", sampled: true, steps: lane_steps("rust-flow", (55, 120)) },
            Shape { name: "rust-flow 2/2", queued: 2, start: base + 122, secs: shard_two + 5, conclusion: "success", sampled: true, steps: lane_steps("rust-flow", (55, shard_two)) },
            Shape {
                name: "node-checks 1/1", queued: 3, start: base + 123, secs: 100, conclusion: if slow { "failure" } else { "success" }, sampled: true,
                steps: lane_steps("node-checks", (55, 95)),
            },
            Shape { name: "browser 1/1", queued: 0, start: base + 120, secs: 0, conclusion: "skipped", sampled: false, steps: vec![] },
            Shape {
                name: "ci-gate", queued: 12, start: base + 300, secs: 4, conclusion: if slow { "failure" } else { "success" }, sampled: false,
                steps: vec![("Set up job", 0, 1), ("Fail when any job failed or was cancelled", 1, 3), ("Complete job", 3, 4)],
            },
        ];
        let jobs: Vec<Built> = shapes.iter().map(|s| built(run, sha, s)).collect();
        let ms = |s: i64| s * 1000;
        let unit = |job: &str, name: &str, from: i64, to: i64, outcome: &str| CiUnit {
            run_id: run.into(), job: job.into(), stage: "rust-flow".into(), unit: name.into(), started_ms: ms(from), ended_ms: Some(ms(to)), ms: Some(if outcome == "hit" { 0 } else { ms(to - from) }), outcome: outcome.into(),
        };
        let task = |job: &str, name: &str, from: i64, to: i64, outcome: &str, shard: Option<&str>| CiTask {
            run_id: run.into(), area: String::new(), task: name.into(), hash: format!("h-{name}"), sha: sha.into(), ts: ms(to), job: job.into(), outcome: outcome.into(), ms: ms(to - from), passed: 1,
            started_ms: Some(ms(from)), ended_ms: Some(ms(to)), cpu_s: Some((to - from) as f64 * 1.3), workflow: Some("ci-compiled-graph".into()), gh_job: Some(job.into()), cache_stage: None, attempt: None,
            restored_key: None, dir_has_hash: None, db_has_hash: None, miss_reason: None, miss_detail: None, cores_used: None, concurrent: None, cpu_avg: None, mem_peak_mb: None, shard: shard.map(String::from),
        };
        let (one, two, node) = (base + 123, base + 122, base + 123);
        let report = CiReport {
            jobs: jobs.iter().map(|b| b.job.clone()).collect(),
            steps: jobs.iter().flat_map(|b| b.steps.clone()).collect(),
            units: vec![
                unit("setup", "crate-proc-macro2", base + 90, base + 110, "ran"),
                unit("rust-flow 1/2", "crate-pipeline/ci_runners", one + 56, one + 118, "ran"),
                unit("rust-flow 2/2", "crate-wf-bucket/flow", two + 56, two + shard_two - 2, "ran"),
                unit("node-checks 1/1", "@tooling/ci-dashboard", node + 56, node + 94, "hit"),
            ],
            tasks: vec![
                task("rust-flow", "crate-pipeline:cargo-flow-ci_runners", one + 58, one + 118, "ran", Some("rust-flow 1/2")),
                task("rust-flow", "crate-wf-bucket:cargo-flow", two + 58, two + shard_two - 2, "ran", None),
                task("node-checks", "@tooling/ci-dashboard:lint", node + 60, node + 61, "hit", None),
                task("node-checks", "@tooling/ci-dashboard:test:unit", node + 61, node + 62, "hit", None),
            ],
            ..CiReport::default()
        };
        (report, jobs.into_iter().flat_map(|b| b.samples).collect())
    }

    /// A database with two sampled runs, an older run from before the sampler, and a sampled run whose id is no run of GitHub's.
    fn golden_store(path: &Path) {
        let base = 1_797_700_000;
        let sampled = [
            run_rows("50400000001", &"a".repeat(40), base, false),
            run_rows("50400000002", &"b".repeat(40), base + 3_600, true),
            run_rows("seeded", &"c".repeat(40), base + 7_200, false),
        ];
        let (unsampled, _) = run_rows("50300000000", &"d".repeat(40), base - 3_600, false);
        ledger_store::with_store(path, async |store| {
            store.write(&unsampled).await?;
            for (report, samples) in &sampled {
                store.write(report).await?;
                store.record_samples(samples).await?;
            }
            Ok(())
        })
        .unwrap();
    }

    fn read(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
    }

    #[test]
    fn given_the_golden_store_when_the_runners_page_is_exported_then_every_file_equals_the_checked_in_golden() {
        // Given a database with two sampled runs of numeric id, an older run with no readings and a sampled run whose id is not numeric
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("ci.sqlite");
        golden_store(&db);
        let out = dir.path().join("runners");

        // When the newest five sampled runs are exported
        let options = Options { runs: 5, generated_at: GENERATED_AT, thresholds: THRESHOLDS, limit_of: &limits, title_of: &title };
        let said = export(&db, &out, &options).unwrap();

        // Then the two numeric sampled runs are written, the newer first
        assert_eq!(said["runs"].as_array().unwrap().iter().map(|r| r["runId"].as_str().unwrap()).collect::<Vec<_>>(), ["50400000002", "50400000001"]);
        let mut written: Vec<String> = std::fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        written.sort();
        assert_eq!(written, ["50400000001.json", "50400000002.json", "index.json"]);
        // And each file equals its golden (`WF_GOLDEN_WRITE=1` rewrites them after a deliberate change; the dashboard's contract test parses the same files)
        let golden = Path::new(GOLDEN);
        if std::env::var("WF_GOLDEN_WRITE").is_ok_and(|v| v == "1") {
            std::fs::create_dir_all(golden).unwrap();
            for file in &written {
                std::fs::write(golden.join(file), serde_json::to_string_pretty(&read(&out.join(file))).unwrap() + "\n").unwrap();
            }
        }
        for file in &written {
            assert_eq!(read(&out.join(file)), read(&golden.join(file)), "{file} differs from {GOLDEN}/{file}; after a deliberate change rerun with WF_GOLDEN_WRITE=1");
        }
    }

    #[test]
    fn given_a_limit_of_one_run_when_exported_then_only_the_newest_sampled_run_is_written_and_has_no_previous() {
        // Given the golden store
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("ci.sqlite");
        golden_store(&db);
        // When one run is exported
        let options = Options { runs: 1, generated_at: GENERATED_AT, thresholds: THRESHOLDS, limit_of: &limits, title_of: &title };
        export(&db, &dir.path().join("out"), &options).unwrap();
        // Then the index holds the newest sampled run only, and with no run exported before it nothing is compared
        let index = read(&dir.path().join("out/index.json"));
        assert_eq!(index["runs"].as_array().unwrap().iter().map(|r| r["runId"].clone()).collect::<Vec<_>>(), [json!("50400000002")]);
        let doc = read(&dir.path().join("out/50400000002.json"));
        assert!(doc["budgets"].as_array().unwrap().iter().all(|b| b["previous"].is_null()), "{}", doc["budgets"]);
    }
}
