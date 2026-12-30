---
title: "Parallelism telemetry: in-runner and cross-runner"
date: 2026-11-20
category: ci
module: ci-pipeline
problem_type: workflow_issue
component: development_workflow
severity: medium
applies_when:
  - "Choosing `--parallel N` for a test stage, or how many jobs and shards a workflow runs"
  - "Deciding whether to merge jobs (each runner pays a fixed cost) or split them (a run is as slow as its slowest job)"
  - "The account's 20 concurrent hosted jobs are the limit and runs queue"
tags: [ci, telemetry, parallelism, runners, ci-database, betterstack]
---

> Historical: this page describes the reusable `pipeline.yml` pipeline and its callers, removed on 16 Dec 2026. The only CI workflow now is `ci-compiled-graph.yml` (`ci-pipeline-on-the-vm.md`).

## The two questions

Hosted runners are 4 vCPU / 16 GB and the account runs at most 20 jobs at once, across every caller workflow (`ci-hosted-backend-core.yml`, `-mobile-core`, `-cli-core`, `-cli-build`, `-backend-build`, `-mobile-build`; all call `pipeline.yml`). Two things decide how fast a push is green and what it costs:

- **In-runner parallelism**: is `wf test run ... --parallel 2` right for 4 cores and 16 GB? Too low leaves the machine idle, too high thrashes it (CPU pressure, swap, memory peak).
- **Cross-runner parallelism**: every extra job pays a fixed cost (checkout, toolchain, cache restore; measured: report 52 s, preflight 58 s, plan 104 s, wf-build 131 s) and takes one of the 20 slots; fewer, fuller jobs leave headroom for other runs, more, smaller jobs shorten the run until the cap makes them queue.

Both are answered from the shared CI database (`wf ci db query "<sql>"`, on a private copy of its sealed file) and from Better Stack gauges. Nothing here is a gate; every verb is best effort.

## What is measured, and by whom

| Source | Writes | Where it runs |
|---|---|---|
| `.github/actions/hosted-setup/sampler.sh` | `stats-<job>.jsonl` every 5 s | beside every hosted job from right after its checkout (artifact `stats-<job>`) |
| `wf ci resources [--send]` | the sampler columns of `jobs`, `tasks` and `steps`; every reading as `runner_samples` | report job, after the `stats-*` and `ci-db-*` artifacts are downloaded and `wf ci timings` has finished, before `wf ci db merge` |
| `wf ci timings [--send]` | `jobs` (+ `queued_s`, `runner`), `steps`, `runs` | report job (already runs) |
| `wf ci concurrency [--phase start\|end]` | `concurrency_samples` | any job; the first job and the report job of each workflow give a start and an end reading |
| `wf ci run` (the build engine's ledger) | `tasks` with `started_ms`, `ended_ms`, `cpu_s`, `shard` | each test job's own database |
| `wf ci run` (the tests' output) | `tests`, gauge `ci.test.duration_s` | each test job's own database |

Wiring is in the workflows, not in the verbs: the verbs take job names from the data (the name each job sets in its job-level `WF_CI_JOB_NAME`, the Actions API job name), never from a list, so a renamed or merged job needs no code change. The rows go to a job-local database (`WF_CI_DB`, else `$RUNNER_TEMP/wf-ci-db/rows.sqlite`); the job's `hosted-stats upload` step ships it and the report job's `wf ci db merge` folds it into the sealed one.

### Lifecycle of a metric

1. **In a job:** the job's env sets `WF_CI_JOB_NAME` to its name as the Actions API lists it (`tests 3/12`, `setup`, `ci-report`). The sampler starts right after checkout (the first step of `setup-job`; in the setup job a step of its own), the earliest a local action can run, and writes that name on its first line. Each Nx task row keeps it as `tasks.shard`. The job writes its rows to its own SQLite file (`rows.sqlite`) and uploads it and its samples as the artifacts `ci-db-<job>` and `stats-<job>`.
2. **End of the run:** the report job downloads the `stats-*` and `ci-db-*` artifacts and runs `wf ci timings` (beside `concurrency` and `cache-misses`) to the end, then `wf ci resources`, then `wf ci db merge`. Resources reads the `jobs` and `steps` rows timings kept, so run in parallel it found no steps and left `idle_s`, `saturated_s` and `iowait_avg` null. It joins each sampler file to its API job by the name on its first line, else by the job that ran on the runner the file names (`jobs.runner`), else by the file name alone, which joins no API job (an older file with neither); `joined` in its JSON says which. It sets the sampler columns of that job's `jobs` row and `steps` rows and writes every reading as a `runner_samples` row. Job names come as `name (i/n)` (a called workflow's matrix) or `name i/n` (one job of a group); `wf_bucket::job_name` reads both, and a skipped group, which the API lists by its unexpanded `matrix.n && format(...)` expression, is stored under its name. `wf ci db merge` pulls `ci/ci-db.sealed` from `refs/wf/state`, merges the job files, prunes, reseals with `CI_DB_KEY` and pushes one commit (up to 5 retries). The merge (`wf_bucket::ci_db::merge`) first gives the working copy the current tables of both stores (`ci-store`, `perf-store`), then copies every table of a job file, `runner_samples` and the perf runs included, row by row: a row whose primary key is stored is kept (the first wins, so merging a file twice adds nothing), and a job file from an older `wf` lends only the columns it has. That copy is the one SQL of the merge left outside the store ports (an `ATTACH`, marked `raw-sql`): `ci-store` 0.6 has no reader for `harness_results`, `command_usage` and `reports`. The prune is the stores' own: `ci-store`'s `Retention::prune` drops every command line (`commands`), every row older than 14 days before the newest job or Nx task (a run stays while a job or a task of it does) and keeps sampler readings (`runner_samples`) for the newest 50 runs with jobs; `perf-store`'s `prune_before` drops the perf runs recorded before that same window. A `VACUUM` then shrinks the file before it is sealed; a sealed file over 90 MiB is refused. `ci-report` is the only writer of run data; a run that dies before it records nothing.
3. **Second writer:** the dashboard workflow's `wf ci cost --publish` writes the `cache_budgets` verdicts through `ci-store`'s `CacheBudget` port, which every job reads back the same way. It reads and writes the same file as `ci-report` without a lock, so an overlap can lose one write; accepted, and the next run repairs it.
4. **Readers:** the plan job (`--weights-from state`), the PR comment, the dashboard and the observatory read the file.

### The sampler (5 s, backward compatible)

Each JSONL line keeps the old keys (`t, cpu, memUsedMb, memTotalMb, load1`; `wf ci comment` still reads only those) and adds `iowaitPct`, `swapUsedMb`, `procsRunning`, `readBytes` / `writeBytes` (block I/O since the last sample, from `/proc/vmstat`), and `psiCpu`, `psiMem`, `psiIo` (kernel pressure `avg10` of `/proc/pressure/*`, `null` when the kernel has none). The first sample alone carries `cores`, `runner` (`RUNNER_NAME`, the join key to `jobs.runner`) and `job` (`WF_CI_JOB_NAME`, the join key to `jobs.job`).

## Tables

All timestamps are epoch seconds unless the column says `_MS`. The keys make a repeated write one row.

**The sampler columns of `jobs`**, one row per job (`run_id, job`; the sampler makes the row when the API's numbers have not arrived yet): `workflow, runner, cores, samples, cpu_avg, cpu_p95` (nearest rank), `cpu_max, iowait_avg, mem_avg_mb, mem_peak_mb, mem_total_mb, swap_peak_mb, load1_max, psi_cpu_max, psi_mem_max, psi_io_max, read_mb, write_mb, duration_s` (first to last sample plus one interval), `idle_s` (seconds with CPU under 25%), `saturated_s` (seconds with CPU over 90% or CPU pressure over 20). `job` is the job's API name (the join above), so the sampler's columns land on the API's row of that job; only a file that joins no job makes a row of its own, named after the artifact. Older runs have a second, artifact-named row per job: join those on `run_id` and `runner`.

**`runner_samples`**, one row per sampler reading (`run_id, job, T`; `job` as in `jobs`): `cpu, mem_used_mb, mem_total_mb, iowait_pct, load1, swap_used_mb, psi_cpu, psi_mem, psi_io, procs_running, read_kb, write_kb` (the reading's `readBytes` / `writeBytes` over 1024). A reading without its time, CPU or memory is no row. The prune keeps the newest 50 runs. **`tasks.shard`** is the job a task ran in as the API names it (`tests 3/12`), from `WF_CI_JOB_NAME`; `gh_job` stays the group of jobs the costs are summed by.

**The resource columns of `tasks`**, set on the row of each Nx task that ran (`run_id, task, hash`; a task the file does not hold is skipped): `started_ms, ended_ms, ms, cpu_s, cores_used` (`cpu_s / seconds`), `concurrent` (tasks of the job overlapping it, itself included), `cpu_avg` and `mem_peak_mb` (the job's samples over the task's interval; null when none overlaps). Nx reports CPU per `run-many`, never per task, so `cpu_s` is the stage's `wf: nx cost` `cpuSeconds` split by each ran task's milliseconds; read `cpu_avg` and `concurrent` beside it. Replayed tasks have no row.

**The sampler columns of `steps`**, set on each step of a job that a sample covers (`run_id, job, step_no`): `step`, `duration_s`, `idle_s` (seconds of the step over which the CPU was under 25%), `saturated_s` (CPU over 90% or CPU pressure over 20), `iowait_avg` (the samples' I/O wait, weighted by the seconds each covers of the step). `job` is the name the step's own row has. A sample at `t` covers the `dt` seconds before it (`dt` the median gap), and its overlap with the step's interval is what counts, so a step shorter than 5 s gets a fraction of a sample. `wf ci resources` joins the steps `wf ci timings` kept in the job-local database (`steps`, so timings runs first in the report job) with the samples of the file joined to that job (above). The samples were already timestamped and reach the report job as the `stats-<job>` artifact. Gauge `ci.step.idle_s{job, step}` is sent for steps over 30 s.

**`tests`**, one row per slow or failed test of a weighted stage (`run_id, job, stage, unit, suite, test`): `ms, outcome` (`ok` or `failed`), `basis`. `unit` is the same unit as in `units` (`crate-wf`, `crate-t3-serve/replay-...`), `suite` the libtest binary (`flow`, `lib`, `integration`) or the vitest file, `test` the libtest path or the vitest `suite > test`. Stable libtest prints no test time, so nothing runs twice and no flag changes (a changed command would move the task hash): `wf ci run` reads the output it already forwards to stderr and stamps each result line as it arrives. `basis` says how far to trust `ms`:

| `basis` | Meaning |
|---|---|
| `serial` | the target runs `--test-threads=1` (`cargo-integration*`, `cargo-e2e*`, `cargo-verify-deployed`, `replay-*`): the time since the previous result is the test's own |
| `gap` | tests run in parallel: the time since the previous result of the same project (or since its binary started). It is the quiet stretch before the result, not the test's own time: a fast test that finishes after a long one's start shows that stretch, and the slow one that finishes right after shows almost none, so the test it names is unreliable (not a lower bound). A `gap` row is never a gauge, and an unknown start (a result before any `Running` line) reads 0 |
| `reported` | the runner printed the time (`<1.250s>` from `--report-time`, or a vitest `12ms`), exact |

Passing tests under 250 ms are not rows (a crate has thousands); every failed test is, until a later call of the stage passes it (that row replaces it). A task Nx replayed from its cache has no rows (its output is old), the output of a failed test's `---- name stdout ----` section is not read, and the same title twice in one file keeps the failed or longer one. Nx's `project: ` prefix is the only handle on a line, so two targets of one crate running at once share a stream: their rows can carry the wrong suite or time. A test of 10 s or more is also the gauge `ci.test.duration_s{stage, unit::test}`, a row of `metrics`. The rows are job-local and the report job's `wf ci db merge` folds them in, like `units`. A vitest line carries its time only when the reporter prints it (the default prints one line per file, `verbose` one per test); `--reporter=json` is not wired, since the commands are the packages' scripts and a changed script moves the Nx hash.

What the slowest tests of a crate are:
```sql
SELECT unit, suite, test, ms, basis FROM tests WHERE unit = 'crate-deploy' ORDER BY ms DESC LIMIT 10;
```
and which test got slower than its median (a trend per test: `SELECT test, run_id, ms FROM tests WHERE test = ? ORDER BY run_id`).

**`steps`**, one row per step of every finished job (`run_id, job, step_no`): `step, started, completed, duration_s, conclusion`. `job` is the API job name, as in `jobs`.

**`jobs`** gained `queued_s` (job `started_at` less `created_at`; null when it never started) and `runner` (`runner_name`). `queued` stays (it also counts the wait of a job cancelled while pending).

**`runs`**, one row per run (`run_id`): `workflow, wall_s` (run start to the last job's end), `runner_s` (sum of job durations), `peak_jobs` (most jobs running at once inside the run), `avg_jobs` (`runner_s / wall_s`), `queue_s_total, queue_s_max, jobs, critical_path_job, critical_path_s, parallel_efficiency` (`runner_s / (wall_s * peak_jobs)`). Skipped jobs are left out. The Actions API does not say which job needs which, so the critical path is the chain from the last job to finish back through whichever job ended last at or before each one's start (a 2 s hand-over tolerance), joined with ` > `; `critical_path_s` is its first start to the last end. The report job itself is not finished when `wf ci timings` runs, so a profile covers the jobs before it.

**`cache_events`**, one row per restore or save of a cache layer of a job (`run_id, job, stage, shard, layer, phase, ts`): `attempt, workflow, key_requested, key_matched, match_kind` (`exact`, `restore-key`, `none`), `size_bytes, duration_ms, outcome` (`ok`, `miss`, `timeout`, `error`, `skipped`), `reason, entries, db_rows, wal_bytes` (Nx's directory, its `cache_outputs` rows and its `-wal`; nx layer only). Written by `wf cache event` from the cache actions ([cache-layers](cache-layers.md#every-restore-and-save-is-a-row-every-miss-has-a-reason-22-nov)).

**`tasks`** gained `workflow, gh_job, cache_stage` (`core-tests-1of3`), `attempt, restored_key, dir_has_hash, db_has_hash` (1, 0 or null: the restored cache directory and Nx's table held the task's hash) and, for a task that ran, `miss_reason` and `miss_detail` (set by `wf ci db merge`). An index on `(task, hash)` answers "which earlier runs executed this hash".

**`concurrency_samples`**, one row per workflow and one for `all` per reading (`run_id, phase, ts, workflow`): `busy` (jobs in progress), `queued`, `runs_active`, `cap` (20; `WF_CI_RUNNER_CAP` overrides), `headroom` (the account's: `cap` less all busy jobs, repeated on each row). The reading is the repository's in-progress and queued runs from the Actions API; another repository on the same account is not seen.

## In the PR comment

**The skeleton.** The comment keeps one shape from its first render to its last, so a live update replaces lines in place and nothing below them jumps (`clis/pipeline-reporting/src/domain/sections.rs` holds the headings and the placeholders). For a hosted workflow the `###` headings are always, in this order: Where the time went, Jobs, Fixed cost and the runner pool, Minutes per job, Trend, Where the idle time is, What to do, Runners during the run (a labelled pipeline) or VM during the run (an unlabelled one), Cache, Cache health, Cache problems, Slowest steps per job. A section whose data is not there yet is its heading over one fixed line, `_loading: waits for <what>_`, or a best estimate marked `so far` (the wall time of the running jobs counted up to now, the Trend table's wall cell, the jobs table's `🔄 N so far`); the real content takes that place when it arrives. A finished run never says `loading`: a section with nothing to show says `_none: <why>_`. Every job GitHub lists is a row of the Jobs table from the start (`⏸️ queued` until it starts, then `🔄 N so far`), a matrix stage's shards appear when GitHub expands them. A section that cannot apply to the workflow is absent in every render, because it is known before the run ends: Trend (not a hosted workflow, a sealed database that does not open, or no history), VM during the run on a labelled pipeline. Runners during the run is not one of them: only the report job knows `WF_CI_RUNNER_STATS_DIR`, so a live update from another job says `loading` there. What stays event-driven: the failure notices at the top (`failing now`, the failed blocks) and the collapsed `<details>` blocks at the bottom (in-runner parallelism, shard split, E2E units, cache details, cost, crates, slow steps) appear when their data does, below everything the skeleton fixes. The headline and verdict lines under the title are fixed lines too.

Each of the six hosted workflows keeps one comment on the pull request (`CI (<label>)`), edited in place by `wf ci live` and finished by `wf ci comment`. The comment is built in the report job **before** `wf ci db merge`, so apart from the Trend section below it does not query the sealed database: it recomputes the same numbers in process (`clis/pipeline/src/infrastructure/ci_telemetry.rs`) from the raw inputs the `wf ci timings|resources|concurrency` verbs read. The report job therefore downloads `ci-db-*` first and gives "Report the run" `WF_CI_LEDGERS`, `WF_CI_CORE_SHARD_KEYS`, `WF_CI_SHARD_KEYS` and `WF_CI_CLI_E2E_SHARD_KEYS`.

| Line in the comment | Source |
|---|---|
| Headline: wall, runner time, peak and average jobs at once, parallel efficiency, jobs that ran; critical path in the verdict | `ci_timings::profile` over the jobs that ran (the `runs` numbers) |
| Fixed cost table: `setup-job`, `install-test-deps` steps, the `wf-build` and `plan` jobs | `ci_timings::step_rows` (`steps`) |
| Queue wait, and a long wait with its concurrency group (workflow, shard index and key from `WF_CI_CORE_SHARD_KEYS`, `WF_CI_SHARD_KEYS`, `WF_CI_CLI_E2E_SHARD_KEYS`) | job `created_at` to `started_at` (`jobs.queued_s`) |
| Runner pool: repo busy / queued / headroom at plan and at report | the plan job's `concurrency_samples` start row; the end reading is taken in process |
| Runner table: vCPU and memory as sampled, CPU avg/p95/peak, iowait, memory, swap, pressure, seconds idle and saturated | the sampler's `stats-<job>.jsonl` (`jobs`); cores come from the sampler, never a constant |
| In-runner parallelism: tasks at once per job and the cores they used | `ci-db-<job>/rows.sqlite` `tasks` with the samples (the resource columns of `tasks`) |
| Where the idle time is: the five steps with most idle seconds, their share and category; the overhead share against the median | this run's steps and the samples, recomputed as `steps` is; the median from `steps` of the last 20 successful runs |
| What to do: one line per amber or red signal | `clis/pipeline/src/infrastructure/ci_actions.rs` (`RULES`) |

**Trend** (`clis/pipeline/src/infrastructure/ci_trend.rs`) is the one section that does read the shared CI database, and the history it reads does not hold this run (the merge comes after the comment). For a hosted run (`runs.workflow` contains `+`) it shows:

| Part | Source |
|---|---|
| A one-row table: this run's wall, critical path and queue against the median of the last 20 successful runs of the same workflow, each with an arrow (up slower, down faster, right within 10%) | this run's profile; `runs` `wall_s`, `critical_path_s`, `queue_s_total` |
| `Longest:` the job of this run's critical path that ran longest, and its longest step (setup and post steps left out) | the run's jobs and their steps |
| One mermaid `xychart-beta` line chart of this run's workflow only, minutes, the last 20 successful runs oldest first (at least 3 runs, else no chart): the total wall time first, then one line per job for the 8 longest jobs by their median, each line its own colour (`plotColorPalette` in an `init` directive that sets no theme, so GitHub's light and dark themes both apply). Mermaid draws no legend, so a line under the chart maps each emoji colour square to its series and median. Every job instance is its own line, a matrix shard named with its shard (`core-tests (3/6)`); the 8 longest instances by their median get a line. Mermaid has no hole to leave in a line (`categories.map` over the data, no null; checked in the 11.4 source), so no instance is ever plotted as 0. The chart covers a window: the instances to draw are the 8 longest (by median) of those with a time in each of the newest 3 runs, and the window is the longest stretch of the newest runs, at least 3, in which all of them have a time. After a shard count change (`core-tests (i/3)` to `core-tests (i/6)`) the new shards are lines over the runs since the change, the total wall time is cut to the same window, and the line under the chart says `The chart covers the last N of M runs` whenever N is under M. An instance with no time in even the newest 3 runs (an old shard name, a skipped job) gets no line: the note under the chart names it. The report and budget jobs have no line either | `runs` for the total, `jobs` (`job`, `secs`) of the same runs for the jobs |

A successful run is one with no job whose `conclusion` is `failure`, `cancelled` or null (skipped is fine), the same rule as the `wf ci db query` analyses. The tables keep no branch: only the pipeline of `dev` merges rows, so the history is dev's. The database is opened as `wf ci db query` opens it (`SUPABASE_DB_URL`, from the environment or the vault; `WF_CI_DB_FILE` names a SQLite file instead, for tests and offline replay). When it cannot be read or holds no history for the run's workflow, or the workflow is not a hosted one, the section is left out of every render and nothing else in the comment changes. A run that is still going has the section from its first render: the history chart and the median are known, this run's critical path and queue cells say `pending (median ...)`, its wall says `... so far`, and `Longest:` says it waits for the run to finish; the finished run fills the cells in place. The workflow is read from the run (`GET /actions/runs/<id>`, once per update) rather than from the profile, which only exists once the run is over. The chart and table together are about 3 KB, far under the 60,000 character cap.

Only jobs that ran, run or wait for a runner are rows; the jobs of the shared `pipeline.yml` that the caller's `stages`/`area` left out are one count under the table. The e2e units are one collapsed block with the pass and fail counts in its summary (open only when a unit failed, failing rows first). Cache health is one row per kind with the job count; `WF_CI_PUSH_GATE=off` (set for the whole pipeline) means a hosted push seeds nothing, so no `replayed-nothing` problem is raised. Stale comments of older heads and of retired labels are removed by `wf ci prune` (run after every live write); see `docs/reference/wf-cli.md`.

**Last run and This run.** Where the idle time is, What to do, Runners during the run, Cache, Cache health, Cache problems and Slowest steps per job each have a Last run and a This run half, from the first render (`ci_skeleton::blocks` and `summary_table`). Last run is the newest finished run of the same workflow with a lower run id in the sealed database (it only holds dev's rows), labelled with its commit (a link) and how long ago; it is built at once by the same builders from `runs`, `jobs`, `steps`, `steps`, `tasks` and `cache_events` read by run id (`clis/pipeline/src/infrastructure/ci_last_run.rs`); what the database has no rows for says `_none recorded_` (a run without a previous one: every half). This run keeps its fixed `_loading: waits for ..._` line and fills in place. Layout: a two-column table `Last run | This run` for the one summary line (overhead, runner machines, cache whole run), and under it, or alone for the other sections, two labelled blocks. Size: the comment is capped at 60 000 characters; every Last run half is cut to 2 000 characters first (`_shortened_` says so), and when the comment is still over 56 000 each shrinks to one line, so only the Last run halves give way.

**Where the idle time is and What to do** (`clis/pipeline/src/infrastructure/ci_actions.rs`). The comment is built before the merge, so like the telemetry it recomputes this run's step rows (from the jobs' steps) and `steps` (from the sampler's files); only the history comes from the sealed database. `RULES` is the one table of signal, thresholds and action, so a test reads what the comment is built from.

| Signal | Measured as | Amber / red | Lever (action) |
|---|---|---|---|
| Wall time | this run's wall against the median of the last 20 successful runs of the workflow | over 10% / 25% slower | the longest critical-path job and its slowest step; re-measure shard weights |
| Overhead share | setup + install + teardown step seconds over all step seconds of the run | over 30% / 45% | make the install a cache hit (`install-test-deps`, `nx-cache`), trim `setup-job`; never merge jobs; names the biggest category |
| Idle share | idle seconds over sampled seconds of all jobs | over 35% / 55% | raise `--parallel` of the idle step, drop the `needs` edge that holds the next stage back; names the category with most idle seconds |
| Parallel efficiency | `runs` | under 0.75 / 0.6 | drop the `needs` edge between independent jobs, re-measure the shard weights |
| Queue wait in total | `runs.queue_s_total` | over 20 s / 60 s | start the heavy stages in waves so the six `core-tests` shards get runners first |
| Nx replay | the worst job's points under the median replay share that job reached in those runs (`tasks`; runs with under 3 tasks of the job are left out) | over 10 / 30 points | find the changed input hash; skip the runner of a shard with nothing to run |
| I/O wait average | the worst job's `iowait_avg` | over 10% / 20% | shrink the `nx-cache` or `sccache-cache` entry, or work on tmpfs |
| Sustained pressure | the worst job's share of seconds spent in stretches of 30 s or more with memory or I/O pressure (`psiMem`, `psiIo`, `avg10`) over 20%, whichever of the two stalled longer; recomputed from the sampler's file, since `jobs` keeps only the peaks, so the previous-run half has no such line | over 2% / 10% | lower `--parallel` in that job's test step (the shard count stays six); for I/O, shrink the cache entry it restores or saves |

A lone high pressure sample (a peak, as a cache restore produces) is no longer a signal: it is green unless the stall lasted. A job whose sampler wrote no memory or I/O pressure has no reading, never a zero.

A value exactly on a threshold is the better level. The categories come from the step name (first match wins): teardown (`Post ...`, `Complete job`), setup (`Set up job`, `setup-job`), cache (`nx-cache`, `sccache-cache`, cache restore or save), install (`install-test-deps`, `install-wf`, pnpm, bun, apt, playwright), e2e boot (an android, emulator, device or browser step that starts, boots or waits), test wait (a test, build, flow, e2e, integration, lint or typecheck step), other. The block needs this run's step rows with samples over them; the overhead median and the replay ceilings need a readable database with earlier runs, the wall line needs the median. Whatever is missing under "Where the idle time is" and "What to do" is a `_loading: ..._` line while the run goes on (the action lines judge the whole run, so they never run on a partial profile) and a `_none: ..._` sentence after it, and the first run after the table existed has no `steps` history (the median is `steps`, which older runs have).

## Better Stack gauges

Same record as `metrics`; labels are `scope` and `name` (see [betterstack-query-recipes](../workflow/betterstack-query-recipes.md)).

| Gauge | scope | name | From |
|---|---|---|---|
| `ci.runners.busy`, `ci.runners.queued`, `ci.runners.headroom` | workflow (`all` for the account) | phase (`start`, `end`) | `wf ci concurrency` |
| `ci.job.cpu_avg`, `cpu_p95`, `cpu_max`, `iowait_avg`, `mem_peak_mb`, `swap_peak_mb`, `psi_cpu_max`, `psi_mem_max`, `psi_io_max`, `idle_s`, `saturated_s` | job | workflow | `wf ci resources --send` |
| `ci.step.idle_s` (steps over 30 s) | job | step | `wf ci resources --send` |
| `ci.cache.events` | layer | `<phase>-<outcome>` (`restore-ok`, `restore-miss`, `save-skipped`...) | `wf cache event` |
| `ci.cache.problems` | layer | `restore-error`, `restore-timeout`, `restore-empty`, `save-error`, `save-timeout`, `save-skipped-tasks-ran` | `wf cache event` |
| `ci.nx.miss_tasks`, `ci.nx.miss_s` | stage | miss reason | `wf ci cache-misses --send` |
| `ci.nx.exact_replay_ratio` | stage | `all` | `wf ci cache-misses --send` |
| `ci.run.runner_s`, `peak_jobs`, `avg_jobs`, `queue_s_total`, `queue_s_max`, `critical_path_s`, `parallel_efficiency` | run id | workflow | `wf ci timings --send` |

## Recipes (`wf ci db query "<sql>"`)

### Why tasks ran instead of replaying, and what the failed restores were

```sql
SELECT miss_reason, COUNT(*) AS tasks, ROUND(SUM(ms) / 1000.0) AS seconds FROM tasks WHERE outcome = 'ran' AND miss_reason IS NOT NULL GROUP BY 1 ORDER BY seconds DESC;
SELECT run_id, job, stage, shard, layer, phase, outcome, reason FROM cache_events WHERE outcome IN ('error', 'timeout') ORDER BY ts DESC LIMIT 20;
```

### Why a run ran what it ran

`wf ci plan jobs` records its plan (`plans`, `plan_jobs`, `plan_targets`) in the setup job's own database. The merge folds it in like any other row. Each target has its hash, the job it went to, its decision (`run`, `saved`, `elsewhere`) and the files that made it run again.

```sql
SELECT target, job, why, changed, ROUND(seconds) AS seconds FROM plan_targets WHERE run_id = '<run id>' AND decision = 'run' ORDER BY seconds DESC;
SELECT target, COUNT(*) AS runs, ROUND(SUM(seconds)) AS seconds FROM plan_targets WHERE decision = 'run' GROUP BY target ORDER BY seconds DESC LIMIT 20;
```

### Fixed overhead share per job

How much of each job is setup that every runner pays. The step patterns are what the hosted jobs run before and after their own work; edit them when the setup steps change.

```sql
SELECT j.job, COUNT(*) AS runs, ROUND(AVG(j.secs)) AS job_s, ROUND(AVG(o.overhead_s)) AS overhead_s,
       ROUND(100.0 * SUM(o.overhead_s) / SUM(j.secs), 1) AS overhead_pct
FROM jobs j
JOIN (SELECT run_id, job, SUM(duration_s) AS overhead_s FROM steps
      WHERE step IN ('Set up job', 'Complete job') OR step LIKE 'Run actions/%' OR step LIKE 'Run ./.github/actions/%' OR step LIKE 'Post %'
      GROUP BY run_id, job) o ON o.run_id = j.run_id AND o.job = j.job
WHERE j.conclusion = 'success' AND j.started > 0
GROUP BY j.job ORDER BY overhead_pct DESC;
```

A job whose `overhead_pct` is high and whose `job_s` is short is a candidate to fold into a neighbour (it costs a runner slot and a fixed cost for little work). The slowest steps by name:

```sql
SELECT job, step, COUNT(*) AS n, ROUND(AVG(duration_s)) AS avg_s, MAX(duration_s) AS max_s FROM steps
WHERE duration_s >= 5 GROUP BY job, step ORDER BY AVG(duration_s) * COUNT(*) DESC LIMIT 30;
```

### In-runner saturation: is `--parallel 4` right?

```sql
SELECT job, COUNT(*) AS runs, MAX(cores) AS cores, ROUND(AVG(cpu_avg)) AS cpu_avg, ROUND(AVG(cpu_p95)) AS cpu_p95, ROUND(MAX(cpu_max)) AS cpu_max,
       ROUND(MAX(psi_cpu_max), 1) AS psi_cpu, ROUND(MAX(psi_mem_max), 1) AS psi_mem, ROUND(MAX(psi_io_max), 1) AS psi_io,
       ROUND(100.0 * MAX(mem_peak_mb) / MAX(mem_total_mb)) AS mem_peak_pct, MAX(swap_peak_mb) AS swap_mb,
       ROUND(100.0 * SUM(idle_s) / SUM(duration_s)) AS idle_pct, ROUND(100.0 * SUM(saturated_s) / SUM(duration_s)) AS saturated_pct
FROM jobs WHERE samples IS NOT NULL GROUP BY job ORDER BY saturated_pct DESC;
```

Reading it (starting points, judge with the wall time of the job beside it):

| What the row says | Meaning | Move |
|---|---|---|
| `idle_pct` high, `cpu_p95` under 60, `mem_peak_pct` under 60, `psi_cpu` near 0 | the runner waits (serial phases, I/O) | raise `--parallel`, or fold a neighbour job into the idle stretch |
| `saturated_pct` high, `psi_cpu` over 20, memory fine | CPU is the limit; more parallelism only queues | keep or lower `--parallel`; split the job across runners instead |
| `psi_mem` over 10, `swap_mb` over 0, or `mem_peak_pct` over 85 | memory pressure; processes are being reclaimed | lower `--parallel`, or split the heavy tasks across runners |
| `psi_io` over 20 with `write_mb` large | disk bound (cache restore, `cargo` target, `node_modules`) | change the cache layout, not the parallelism |

Per task (which tasks use how many cores, and how many ran together):

```sql
SELECT task, COUNT(*) AS runs, ROUND(AVG(ms) / 1000.0, 1) AS avg_s, ROUND(AVG(cores_used), 2) AS cores_used, ROUND(AVG(concurrent), 1) AS together,
       ROUND(AVG(cpu_avg)) AS cpu_avg_seen, ROUND(MAX(mem_peak_mb)) AS mem_peak_mb
FROM tasks WHERE cores_used IS NOT NULL GROUP BY task ORDER BY SUM(ms) DESC LIMIT 20;
```

A task that uses under 1 core while `together` is 1 is serial work another task could share the runner with.

The runner behind a job name (the join between the two naming schemes):

```sql
SELECT j.job, r.job AS stats_job, r.cpu_p95, r.mem_peak_mb FROM jobs j JOIN jobs r ON r.run_id = j.run_id AND r.runner = j.runner
WHERE j.run_id = '<run id>' ORDER BY j.job;
```

### Cross-runner concurrency timeline vs the 20 cap

Concurrent jobs per minute across all runs of the last day, from the jobs' own intervals (`jobs.started` to `started + secs`; a job counts in every minute it overlaps). It sees the jobs of every run whose report job ran `wf ci timings`.

```sql
WITH RECURSIVE m(minute) AS (
  SELECT (CAST(strftime('%s', 'now', '-1 day') AS INTEGER) / 60) * 60
  UNION ALL SELECT minute + 60 FROM m WHERE minute < CAST(strftime('%s', 'now') AS INTEGER)
)
SELECT datetime(minute, 'unixepoch') AS at, COUNT(j.job) AS busy, 20 - COUNT(j.job) AS headroom
FROM m LEFT JOIN jobs j ON j.started > 0 AND j.started < m.minute + 60 AND j.started + j.secs > m.minute
GROUP BY minute ORDER BY minute;
```

How often the cap bound (wrap the same CTE):

```sql
WITH RECURSIVE m(minute) AS (
  SELECT (CAST(strftime('%s', 'now', '-7 day') AS INTEGER) / 60) * 60
  UNION ALL SELECT minute + 60 FROM m WHERE minute < CAST(strftime('%s', 'now') AS INTEGER)
), per_minute AS (
  SELECT minute, COUNT(j.job) AS busy FROM m LEFT JOIN jobs j ON j.started > 0 AND j.started < m.minute + 60 AND j.started + j.secs > m.minute GROUP BY minute
)
SELECT MAX(busy) AS peak, SUM(busy >= 20) AS minutes_at_cap, SUM(busy >= 16) AS minutes_near_cap, SUM(busy > 0) AS minutes_active FROM per_minute;
```

The live readings (what the API said when a run started and ended, including queued jobs the interval table cannot see):

```sql
SELECT datetime(ts, 'unixepoch') AS at, run_id, phase, busy, queued, runs_active, headroom FROM concurrency_samples WHERE workflow = 'all' ORDER BY ts DESC LIMIT 50;
```

A `queued` above 0 with `headroom` 0 is the cap binding. A `queued` above 0 with headroom left is GitHub's own start delay, not the cap.

### Queue wait by hour

```sql
SELECT strftime('%Y-%m-%d %H:00', started, 'unixepoch') AS hour, COUNT(*) AS jobs, ROUND(AVG(queued_s), 1) AS avg_wait_s, MAX(queued_s) AS max_wait_s, SUM(queued_s > 30) AS over_30s
FROM jobs WHERE started > 0 AND queued_s IS NOT NULL GROUP BY hour ORDER BY hour DESC LIMIT 48;
```

### Runner-seconds per workflow

```sql
SELECT workflow, COUNT(*) AS runs, ROUND(SUM(runner_s) / 3600.0, 2) AS runner_hours, ROUND(AVG(runner_s)) AS avg_runner_s, ROUND(AVG(wall_s)) AS avg_wall_s,
       ROUND(AVG(peak_jobs), 1) AS avg_peak_jobs, ROUND(AVG(parallel_efficiency), 2) AS efficiency, ROUND(AVG(queue_s_total)) AS queue_s
FROM runs GROUP BY workflow ORDER BY runner_hours DESC;
```

Where a workflow's runner-seconds go, by job:

```sql
SELECT p.workflow, j.kind, COUNT(*) AS jobs, ROUND(SUM(j.secs) / 3600.0, 2) AS runner_hours, ROUND(AVG(j.secs)) AS avg_s
FROM jobs j JOIN runs p ON p.run_id = j.run_id WHERE j.started > 0 GROUP BY p.workflow, j.kind ORDER BY runner_hours DESC;
```

The runs furthest from ideal parallelism, and what holds them back:

```sql
SELECT run_id, workflow, wall_s, runner_s, peak_jobs, ROUND(parallel_efficiency, 2) AS efficiency, critical_path_s, critical_path_job FROM runs ORDER BY parallel_efficiency LIMIT 20;
```

Low efficiency with a `critical_path_s` close to `wall_s` is a serial chain (shorten or split its slowest link); low efficiency with a long chain of short jobs is fixed overhead (fold them).

Which steps leave the CPU idle, and in which runs (the cheapest recoverable seconds):

```sql
SELECT step, COUNT(*) AS runs, ROUND(AVG(idle_s)) AS idle_s, ROUND(AVG(duration_s)) AS duration_s FROM steps GROUP BY step ORDER BY SUM(idle_s) DESC LIMIT 20;
```

## Limits worth knowing

- Samples are 5 s apart: a task shorter than that sees one sample, so `cpu_avg` is a coarse number for it.
- The resource columns of `tasks` exist for jobs whose database reached the report job (`ci-db-<job>` artifact) and whose Nx ledger recorded intervals; a job that ran before the intervals existed has `started_ms` 0 and no row.
- `tests` is written when the stage's Nx run ends, so a shard cancelled while hung leaves no test rows; the run's last printed `test ... ok` line in the job log is then the nearest evidence of which test it was in. A process a test leaves running can hold Nx's output open: the capture stops waiting 2 s after Nx exits.
- `steps` has no sampler columns for a step the sampler's file does not cover (a job with no `stats-<job>` artifact, or a step that ended before its first sample) and none at all before the report job that carries it ran; a step's seconds are whole (the API's timestamps), the samples' coverage is not.
- The 20-job cap is an account limit; `concurrency_samples` and the interval timeline see this repository only.
- A job cancelled while pending ran 0 s: it is in `jobs` with `started` 0, and in no timeline.
- The tables of the earlier layout (`NX_TASKS`, `CI_JOBS`, `CI_JOB_RESOURCES`, `CI_TASK_RESOURCES`, `CI_STEPS`, `CI_STEP_RESOURCES`, `CI_RUN_PROFILE`, `CI_DASHBOARD_SUGGESTIONS`, `CI_UNITS`, `CI_TESTS`, `CI_COMMANDS`, `CI_CACHE_EVENTS`, `CI_METRICS`, and the app measurements' `APP_FRAME_METRICS`, `APP_REACT_METRICS`, `APP_SCREEN_COMMITS`) are dropped by the stores' `m0003_drop_legacy` (`ci-store`) and `m0002_drop_legacy` (`perf-store`) migrations when a database is opened; their rows are not carried over, so a query by an old name fails.

## One catalogue, two sinks

Every CI gauge is named in `clis/wf-bucket/src/domain/ci_metric_catalog.rs` (name, unit, what its two labels hold, which verb sends it); `Gauges::set` refuses a name the catalogue lacks and says so as a `ci.metrics.unknown` event, and a flow test fails when a gauge name appears in the sources without an entry or the other way round. `Gauges::send` gives a batch to two `MetricsSink` adapters: `LocalDbSink` (rows of `metrics` in the job's own database, written even when the metrics source is down or unconfigured) and the Better Stack OTLP sink.
