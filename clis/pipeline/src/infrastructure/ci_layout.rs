//! The layout function of the CI graph compiler: the jobs, their work and their dependencies in; the jobs, shards and chains out.
//! Pure: no I/O, deterministic. Every accepted change is judged by the same list-schedule oracle, so a layout is never slower than the baseline it started from.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: String,
    /// The original jobs run in this one, in order (one id for an unmerged job).
    pub members: Vec<String>,
    /// Seconds of work of one shard, without the setup every runner pays.
    pub work_s: f64,
    /// Runners the job occupies at once.
    pub shards: usize,
    /// Whether its work can be cut into more shards (a test suite) or is one indivisible task (a build).
    pub splittable: bool,
    pub deps: Vec<usize>,
}

/// The seconds from the start of the run until the last job ends, a list schedule under `cap` runner slots, longest remaining chain first.
pub fn makespan(jobs: &[Job], setup_s: f64, cap: usize) -> f64 {
    let n = jobs.len();
    let mut tail = vec![0.0_f64; n];
    for i in order_reversed(jobs) {
        let next = (0..n).filter(|j| jobs[*j].deps.contains(&i)).map(|j| tail[j]).fold(0.0, f64::max);
        tail[i] = setup_s + jobs[i].work_s + next;
    }
    let (mut done, mut started) = (vec![None::<f64>; n], vec![false; n]);
    let (mut running, mut now, mut busy) = (Vec::<(f64, usize)>::new(), 0.0_f64, 0usize);
    while started.iter().any(|s| !s) || !running.is_empty() {
        let mut ready: Vec<usize> = (0..n).filter(|i| !started[*i] && jobs[*i].deps.iter().all(|d| done[*d].is_some())).collect();
        ready.sort_by(|a, b| tail[*b].total_cmp(&tail[*a]).then(a.cmp(b)));
        for i in ready {
            let slots = jobs[i].shards.min(cap).max(1);
            if busy + slots <= cap || busy == 0 {
                started[i] = true;
                busy += slots;
                running.push((now + setup_s + jobs[i].work_s, i));
            }
        }
        running.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some((end, i)) = running.pop() else { break };
        now = end;
        busy -= jobs[i].shards.min(cap).max(1);
        done[i] = Some(end);
    }
    now
}

fn order_reversed(jobs: &[Job]) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::new();
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    fn visit(i: usize, jobs: &[Job], seen: &mut BTreeSet<usize>, order: &mut Vec<usize>) {
        if seen.insert(i) {
            for d in &jobs[i].deps {
                visit(*d, jobs, seen, order);
            }
            order.push(i);
        }
    }
    for i in 0..jobs.len() {
        visit(i, jobs, &mut seen, &mut order);
    }
    order.reverse();
    order
}

/// How many shards a job of `work_s` seconds is cut into: one more while it saves more than the setup a new runner costs.
pub fn shards_for(work_s: f64, setup_s: f64, cap: usize) -> usize {
    let mut k = 1;
    while k < cap && work_s / k as f64 - work_s / (k + 1) as f64 > setup_s {
        k += 1;
    }
    k
}

/// Longest-processing-time packing of task durations into `k` shards: the index lists, the heaviest shard first.
#[cfg(test)] // the emitter takes it over when it cuts task lists into shards (C5)
pub fn balance(durations: &[f64], k: usize) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..durations.len()).collect();
    order.sort_by(|a, b| durations[*b].total_cmp(&durations[*a]).then(a.cmp(b)));
    let (mut shards, mut load) = (vec![Vec::new(); k.max(1)], vec![0.0_f64; k.max(1)]);
    for t in order {
        let lightest = (0..load.len()).min_by(|a, b| load[*a].total_cmp(&load[*b]).then(a.cmp(b))).unwrap_or(0);
        shards[lightest].push(t);
        load[lightest] += durations[t];
    }
    shards.sort_by(|a, b| b.iter().map(|t| durations[*t]).sum::<f64>().total_cmp(&a.iter().map(|t| durations[*t]).sum::<f64>()));
    shards
}

/// The baseline cut into the layout: each splittable job gets the shard count that pays for its setup, then chain links (a job whose only
/// dependent is a job whose only dependency it is, of the same width) are run in one runner when that is not slower. A job with several
/// dependents is never merged into one of them: that would serialise the others behind it.
pub fn layout(baseline: &[Job], setup_s: f64, cap: usize) -> Vec<Job> {
    let mut jobs = baseline.to_vec();
    for j in &mut jobs {
        if j.splittable {
            let total = j.work_s * j.shards as f64;
            j.shards = shards_for(total, setup_s, cap);
            j.work_s = total / j.shards as f64;
        }
    }
    if makespan(&jobs, setup_s, cap) > makespan(baseline, setup_s, cap) {
        jobs = baseline.to_vec();
    }
    loop {
        let Some(merged) = (0..jobs.len()).find_map(|b| chain_link(&jobs, b).map(|a| merge(&jobs, a, b)).filter(|m| makespan(m, setup_s, cap) <= makespan(&jobs, setup_s, cap))) else { return jobs };
        jobs = merged;
    }
}

fn chain_link(jobs: &[Job], b: usize) -> Option<usize> {
    let [a] = jobs[b].deps.as_slice() else { return None };
    let dependents = jobs.iter().filter(|j| j.deps.contains(a)).count();
    (dependents == 1 && jobs[*a].shards == jobs[b].shards && jobs[*a].splittable == jobs[b].splittable).then_some(*a)
}

fn merge(jobs: &[Job], a: usize, b: usize) -> Vec<Job> {
    let mut joined = jobs[a].clone();
    joined.id = format!("{}+{}", jobs[a].id, jobs[b].id);
    joined.members.extend(jobs[b].members.clone());
    joined.work_s += jobs[b].work_s;
    let at = |old: usize| old - usize::from(old > b);
    let mut out: Vec<Job> = Vec::new();
    for (i, j) in jobs.iter().enumerate() {
        if i == b {
            continue;
        }
        let mut j = if i == a { joined.clone() } else { j.clone() };
        j.deps = j.deps.iter().map(|d| if *d == b { a } else { *d }).map(at).collect();
        out.push(j);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, work_s: f64, shards: usize, splittable: bool, deps: &[usize]) -> Job {
        Job { id: id.into(), members: vec![id.into()], work_s, shards, splittable, deps: deps.to_vec() }
    }

    #[test]
    fn a_chain_runs_in_one_runner_and_a_fan_out_keeps_its_branches_apart() {
        // Given plan, then build, then two tests that both need the build
        let baseline = [job("plan", 10.0, 1, false, &[]), job("build", 60.0, 1, false, &[0]), job("a", 100.0, 1, false, &[1]), job("b", 100.0, 1, false, &[1])];

        // When it is laid out with a 30 s setup per runner
        let out = layout(&baseline, 30.0, 20);

        // Then plan and build share a runner and the two tests stay parallel, saving one setup
        assert_eq!(out.iter().map(|j| j.members.len()).collect::<Vec<_>>(), vec![2, 1, 1]);
        assert_eq!(makespan(&baseline, 30.0, 20) - makespan(&out, 30.0, 20), 30.0);
    }

    #[test]
    fn a_big_suite_is_cut_until_a_shard_no_longer_pays_for_its_setup() {
        // Given a 600 s suite and a 60 s setup
        // When the shard count is chosen
        let k = shards_for(600.0, 60.0, 20);

        // Then one more shard stops paying at 3 (600/3 - 600/4 = 50 < 60)
        assert_eq!(k, 3);
    }

    #[test]
    fn longest_first_packing_balances_the_shards() {
        // Given tasks of 7, 5, 4, 3, 1 seconds
        // When they are packed into 2 shards
        let shards = balance(&[7.0, 5.0, 4.0, 3.0, 1.0], 2);

        // Then the loads are 10 and 10
        let loads: Vec<f64> = shards.iter().map(|s| s.iter().map(|t| [7.0, 5.0, 4.0, 3.0, 1.0][*t]).sum()).collect();
        assert_eq!(loads, vec![10.0, 10.0]);
    }

    /// A seeded generator so a failing case replays.
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn a_layout_is_never_slower_than_its_baseline_and_keeps_every_job() {
        for seed in 1..=300u64 {
            // Given a random DAG of up to 12 jobs with random work, widths and a random setup and cap
            let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let n = 2 + (next(&mut s) % 11) as usize;
            let baseline: Vec<Job> = (0..n)
                .map(|i| {
                    let deps: Vec<usize> = (0..i).filter(|_| next(&mut s).is_multiple_of(3)).collect();
                    job(&format!("j{i}"), 5.0 + (next(&mut s) % 400) as f64, 1 + (next(&mut s) % 4) as usize, next(&mut s).is_multiple_of(2), &deps)
                })
                .collect();
            let (setup, cap) = (5.0 + (next(&mut s) % 90) as f64, 4 + (next(&mut s) % 17) as usize);

            // When it is laid out
            let out = layout(&baseline, setup, cap);

            // Then the run is not slower, every original job is still run once, and the dependencies still point backwards-free into the job list
            assert!(makespan(&out, setup, cap) <= makespan(&baseline, setup, cap) + 1e-9, "seed {seed}");
            let mut members: Vec<String> = out.iter().flat_map(|j| j.members.clone()).collect();
            members.sort();
            let mut original: Vec<String> = baseline.iter().map(|j| j.id.clone()).collect();
            original.sort();
            assert_eq!(members, original, "seed {seed}");
            assert!(out.iter().all(|j| j.deps.iter().all(|d| *d < out.len())), "seed {seed}");
        }
    }
}
