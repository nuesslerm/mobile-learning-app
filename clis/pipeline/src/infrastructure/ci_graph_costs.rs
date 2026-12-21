//! Job costs for `wf ci graph --simulate`, read from the shared CI database and normalised for the cache.

use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

const RECENT_RUNS: usize = 40;

const JOBS: &str = "SELECT j.run_id, COALESCE(j.workflow, r.workflow) AS workflow, j.job, j.secs, j.ts FROM CI_JOB j LEFT JOIN CI_RUN r ON r.run_id = j.run_id WHERE (j.conclusion = 'success' OR j.conclusion IS NULL) AND j.secs > 0 AND COALESCE(j.workflow, r.workflow) IS NOT NULL";
const TASKS: &str = "SELECT run_id, gh_job, MAX(outcome = 'ran') AS ran FROM CI_TASK WHERE gh_job IS NOT NULL GROUP BY run_id, gh_job";

/// The cost table of the newest green runs of each workflow, read from the shared CI database.
pub(crate) fn from_db() -> Result<Value, String> {
    Ok(table(&super::ci_db_verb::rows(JOBS)?, &super::ci_db_verb::rows(TASKS)?))
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q).ceil() as usize]
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    v
}

/// `expected_s = hit_rate × median(hit runs) + (1 − hit_rate) × p75(miss runs)` per shard; `cold_s` is the p75 of the miss runs.
/// A job whose runs never have task rows has no cache dimension: its median is both numbers.
pub(crate) fn table(jobs: &[Value], tasks: &[Value]) -> Value {
    let task_state: BTreeMap<(&str, &str), bool> = tasks.iter().filter_map(|t| Some(((t["run_id"].as_str()?, t["gh_job"].as_str()?), t["ran"].as_i64() == Some(1)))).collect();
    let mut newest: BTreeMap<&str, BTreeMap<&str, i64>> = BTreeMap::new();
    for j in jobs {
        let (Some(workflow), Some(run)) = (j["workflow"].as_str(), j["run_id"].as_str()) else { continue };
        let at = newest.entry(workflow).or_default().entry(run).or_insert(0);
        *at = (*at).max(j["ts"].as_i64().unwrap_or(0));
    }
    let keep: BTreeSet<(&str, &str)> = newest
        .iter()
        .flat_map(|(workflow, runs)| {
            let mut by_age: Vec<_> = runs.iter().collect();
            by_age.sort_by(|a, b| b.1.cmp(a.1));
            by_age.into_iter().take(RECENT_RUNS).map(move |(run, _)| (*workflow, *run))
        })
        .collect();
    // (workflow key, job base name) -> run -> shard seconds
    let mut grouped: BTreeMap<(String, String), BTreeMap<&str, Vec<f64>>> = BTreeMap::new();
    for j in jobs {
        let (Some(workflow), Some(run), Some(job)) = (j["workflow"].as_str(), j["run_id"].as_str(), j["job"].as_str()) else { continue };
        if keep.contains(&(workflow, run)) {
            let key = (workflow.split('+').next().unwrap_or(workflow).to_string(), wf_bucket::job_name::split(job).0.to_string());
            grouped.entry(key).or_default().entry(run).or_default().push(j["secs"].as_f64().unwrap_or(0.0));
        }
    }
    let mut workflows: Map<String, Value> = Map::new();
    for ((workflow, job), runs) in grouped {
        let (mut hit, mut miss, mut all, mut counts) = (vec![], vec![], vec![], vec![]);
        for (run, shards) in &runs {
            counts.push(shards.len() as f64);
            all.extend(shards);
            match task_state.get(&(*run, job.as_str())) {
                Some(true) => miss.extend(shards),
                Some(false) => hit.extend(shards),
                None => {}
            }
        }
        let (all, hit, miss, counts) = (sorted(all), sorted(hit), sorted(miss), sorted(counts));
        let (expected, cold) = match (hit.is_empty(), miss.is_empty()) {
            (true, true) => (percentile(&all, 0.5), percentile(&all, 0.5)),
            (false, true) => (percentile(&hit, 0.5), percentile(&hit, 0.5)),
            (true, false) => (percentile(&miss, 0.75), percentile(&miss, 0.75)),
            (false, false) => {
                let (hit_runs, miss_runs) = (runs.keys().filter(|r| task_state.get(&(**r, job.as_str())) == Some(&false)).count() as f64, runs.keys().filter(|r| task_state.get(&(**r, job.as_str())) == Some(&true)).count() as f64);
                let rate = hit_runs / (hit_runs + miss_runs);
                (rate * percentile(&hit, 0.5) + (1.0 - rate) * percentile(&miss, 0.75), percentile(&miss, 0.75))
            }
        };
        let entry = json!({"expected_s": expected.round(), "cold_s": cold.round(), "shards": percentile(&counts, 0.5) as u64});
        workflows.entry(workflow).or_insert_with(|| json!({})).as_object_mut().map(|m| m.insert(job, entry));
    }
    json!({"default_s": 0, "workflows": workflows})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(run: &str, name: &str, secs: i64, ts: i64) -> Value {
        json!({"run_id": run, "workflow": "backend_build+deploy", "job": name, "secs": secs, "ts": ts})
    }

    fn task(run: &str, gh_job: &str, ran: i64) -> Value {
        json!({"run_id": run, "gh_job": gh_job, "ran": ran})
    }

    #[test]
    fn expected_cost_weighs_the_hit_median_against_the_miss_p75() {
        // Given four runs of a sharded job, three replayed from the cache in 10 s and one that ran in 100 s
        let jobs: Vec<Value> = [("r1", 10), ("r2", 10), ("r3", 10), ("r4", 100)].iter().flat_map(|(r, s)| [job(r, "tests (1/2)", *s, 1), job(r, "tests (2/2)", *s, 1)]).collect();
        let tasks = [task("r1", "tests", 0), task("r2", "tests", 0), task("r3", "tests", 0), task("r4", "tests", 1)];

        // When the table is built
        let t = table(&jobs, &tasks);

        // Then a shard is expected at 0.75 × 10 + 0.25 × 100, the cold case is 100 and both shards are counted
        let entry = &t["workflows"]["backend_build"]["tests"];
        assert_eq!((entry["expected_s"].as_f64(), entry["cold_s"].as_f64(), entry["shards"].as_u64()), (Some(33.0), Some(100.0), Some(2)));
    }

    #[test]
    fn given_lane_shards_named_without_parentheses_when_the_table_is_built_then_they_are_one_lane_whose_task_rows_apply() {
        // Given two runs of a two-shard lane named the bare way, one replayed in 20 s and one that ran in 200 s, with the lane's task rows
        let jobs: Vec<Value> = [("r1", 20), ("r2", 200)].iter().flat_map(|(r, s)| [job(r, "rust-flow 1/2", *s, 1), job(r, "rust-flow 2/2", *s, 1)]).collect();
        let tasks = [task("r1", "rust-flow", 0), task("r2", "rust-flow", 1)];

        // When the table is built
        let t = table(&jobs, &tasks);

        // Then the shards are one entry of the lane, weighing the replayed median against the miss p75, with both shards counted
        assert_eq!(t["workflows"]["backend_build"].as_object().unwrap().keys().collect::<Vec<_>>(), ["rust-flow"]);
        let entry = &t["workflows"]["backend_build"]["rust-flow"];
        assert_eq!((entry["expected_s"].as_f64(), entry["cold_s"].as_f64(), entry["shards"].as_u64()), (Some(110.0), Some(200.0), Some(2)));
    }

    #[test]
    fn a_job_without_task_rows_costs_its_median() {
        // Given a job that never has task rows
        let jobs = [job("r1", "plan", 40, 1), job("r2", "plan", 60, 2), job("r3", "plan", 50, 3)];

        // When the table is built
        let t = table(&jobs, &[]);

        // Then expected and cold are both the median
        let entry = &t["workflows"]["backend_build"]["plan"];
        assert_eq!((entry["expected_s"].as_f64(), entry["cold_s"].as_f64()), (Some(50.0), Some(50.0)));
    }
}
