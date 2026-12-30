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
| `wf ci resources [--send]` | the sampler columns of `CI_JOB`, `CI_TASK` and `CI_STEP`; every reading as `CI_SAMPLE` | report job, after the `stats-*` and `ci-db-*` artifacts are downloaded and `wf ci timings` has finished, before `wf ci db merge` |
| `wf ci timings [--send]` | `CI_JOB` (+ `QUEUED_S`, `RUNNER`), `CI_STEP`, `CI_RUN` | report job (already runs) |
| `wf ci concurrency [--phase start\|end]` | `CI_CONCURRENCY` | any job; the first job and the report job of each workflow give a start and an end reading |
| `wf ci run` (the build engine's ledger) | `CI_TASK` with `STARTED_MS`, `ENDED_MS`, `CPU_S`, `SHARD` | each test job's own database |
| `wf ci run` (the tests' output) | `CI_TEST`, gauge `ci.test.duration_s` | each test job's own database |

Wiring is in the workflows, not in the verbs: the verbs take job names from the data (the name each job sets in its job-level `WF_CI_JOB_NAME`, the Actions API job name), never from a list, so a renamed or merged job needs no code change. The rows go to a job-local database (`WF_CI_DB`, else `$RUNNER_TEMP/wf-ci-db/rows.sqlite`); the job's `hosted-stats upload` step ships it and the report job's `wf ci db merge` folds it into the sealed one.

### Lifecycle of a metric

1. **In a job:** the job's env sets `WF_CI_JOB_NAME` to its name as the Actions API lists it (`tests 3/12`, `setup`, `ci-report`). The sampler starts right after checkout (the first step of `setup-job`; in the setup job a step of its own), the earliest a local action can run, and writes that name on its first line. Each Nx task row keeps it as `CI_TASK.SHARD`. The job writes its rows to its own SQLite file (`rows.sqlite`) and uploads it and its samples as the artifacts `ci-db-<job>` and `stats-<job>`.
2. **End of the run:** the report job downloads the `stats-*` and `ci-db-*` artifacts and runs `wf ci timings` (beside `concurrency` and `cache-misses`) to the end, then `wf ci resources`, then `wf ci db merge`. Resources reads the `CI_JOB` and `CI_STEP` rows timings kept, so run in parallel it found no steps and left `IDLE_S`, `SATURATED_S` and `IOWAIT_AVG` null. It joins each sampler file to its API job by the name on its first line, else by the job that ran on the runner the file names (`CI_JOB.RUNNER`), else by the file name alone, which joins no API job (an older file with neither); `joined` in its JSON says which. It sets the sampler columns of that job's `CI_JOB` row and `CI_STEP` rows and writes every reading as a `CI_SAMPLE` row. Job names come as `name (i/n)` (a called workflow's matrix) or `name i/n` (one job of a group); `wf_bucket::job_name` reads both, and a skipped group, which the API lists by its unexpanded `matrix.n && format(...)` expression, is stored under its name. `wf ci db merge` pulls `ci/ci-db.sealed` from `refs/wf/state`, merges the job files, prunes, reseals with `CI_DB_KEY` and pushes one commit (up to 5 retries). The merge (`wf_bucket::ci_db::merge`) first gives the working copy the current tables of both stores (`ci-store`, `perf-store`), then copies every table of a job file, `CI_SAMPLE` and the perf runs included, row by row: a row whose primary key is stored is kept (the first wins, so merging a file twice adds nothing), and a job file from an older `wf` lends only the columns it has. That copy is the one SQL of the merge left outside the store ports (an `ATTACH`, marked `raw-sql`): `ci-store` 0.6 has no reader for `TEST_RESULTS`, `WF_USAGE` and `HEALTH_REPORTS`. The prune is the stores' own: `ci-store`'s `Retention::prune` drops every command line (`CI_COMMAND`), every row older than 14 days before the newest job or Nx task (a run stays while a job or a task of it does) and keeps sampler readings (`CI_SAMPLE`) for the newest 50 runs with jobs; `perf-store`'s `prune_before` drops the perf runs recorded before that same window. A `VACUUM` then shrinks the file before it is sealed; a sealed file over 90 MiB is refused. `ci-report` is the only writer of run data; a run that dies before it records nothing.
3. **Second writer:** the dashboard workflow's `wf ci cost --publish` writes the `CACHE_BUDGET` verdicts through `ci-store`'s `CacheBudget` port, which every job reads back the same way. It reads and writes the same file as `ci-report` without a lock, so an overlap can lose one write; accepted, and the next run repairs it.
4. **Readers:** the plan job (`--weights-from state`), the PR comment, the dashboard and the observatory read the file.

### The sampler (5 s, backward compatible)

Each JSONL line keeps the old keys (`t, cpu, memUsedMb, memTotalMb, load1`; `wf ci comment` still reads only those) and adds `iowaitPct`, `swapUsedMb`, `procsRunning`, `readBytes` / `writeBytes` (block I/O since the last sample, from `/proc/vmstat`), and `psiCpu`, `psiMem`, `psiIo` (kernel pressure `avg10` of `/proc/pressure/*`, `null` when the kernel has none). The first sample alone carries `cores`, `runner` (`RUNNER_NAME`, the join key to `CI_JOB.RUNNER`) and `job` (`WF_CI_JOB_NAME`, the join key to `CI_JOB.JOB`).

## Tables

All timestamps are epoch seconds unless the column says `_MS`. The keys make a repeated write one row.

**The sampler columns of `CI_JOB`**, one row per job (`RUN_ID, JOB`; the sampler makes the row when the API's numbers have not arrived yet): `WORKFLOW, RUNNER, CORES, SAMPLES, CPU_AVG, CPU_P95` (nearest rank), `CPU_MAX, IOWAIT_AVG, MEM_AVG_MB, MEM_PEAK_MB, MEM_TOTAL_MB, SWAP_PEAK_MB, LOAD1_MAX, PSI_CPU_MAX, PSI_MEM_MAX, PSI_IO_MAX, READ_MB, WRITE_MB, DURATION_S` (first to last sample plus one interval), `IDLE_S` (seconds with CPU under 25%), `SATURATED_S` (seconds with CPU over 90% or CPU pressure over 20). `JOB` is the job's API name (the join above), so the sampler's columns land on the API's row of that job; only a file that joins no job makes a row of its own, named after the artifact. Older runs have a second, artifact-named row per job: join those on `RUN_ID` and `RUNNER`.

**`CI_SAMPLE`**, one row per sampler reading (`RUN_ID, JOB, T`; `JOB` as in `CI_JOB`): `CPU, MEM_USED_MB, MEM_TOTAL_MB, IOWAIT_PCT, LOAD1, SWAP_USED_MB, PSI_CPU, PSI_MEM, PSI_IO, PROCS_RUNNING, READ_KB, WRITE_KB` (the reading's `readBytes` / `writeBytes` over 1024). A reading without its time, CPU or memory is no row. The prune keeps the newest 50 runs. **`CI_TASK.SHARD`** is the job a task ran in as the API names it (`tests 3/12`), from `WF_CI_JOB_NAME`; `GH_JOB` stays the group of jobs the costs are summed by.

**The resource columns of `CI_TASK`**, set on the row of each Nx task that ran (`RUN_ID, TASK, HASH`; a task the file does not hold is skipped): `STARTED_MS, ENDED_MS, MS, CPU_S, CORES_USED` (`CPU_S / SECONDS`), `CONCURRENT` (tasks of the job overlapping it, itself included), `CPU_AVG` and `MEM_PEAK_MB` (the job's samples over the task's interval; null when none overlaps). Nx reports CPU per `run-many`, never per task, so `CPU_S` is the stage's `wf: nx cost` `cpuSeconds` split by each ran task's milliseconds; read `CPU_AVG` and `CONCURRENT` beside it. Replayed tasks have no row.

**The sampler columns of `CI_STEP`**, set on each step of a job that a sample covers (`RUN_ID, JOB, STEP_NO`): `STEP`, `DURATION_S`, `IDLE_S` (seconds of the step over which the CPU was under 25%), `SATURATED_S` (CPU over 90% or CPU pressure over 20), `IOWAIT_AVG` (the samples' I/O wait, weighted by the seconds each covers of the step). `JOB` is the name the step's own row has. A sample at `t` covers the `dt` seconds before it (`dt` the median gap), and its overlap with the step's interval is what counts, so a step shorter than 5 s gets a fraction of a sample. `wf ci resources` joins the steps `wf ci timings` kept in the job-local database (`CI_STEP`, so timings runs first in the report job) with the samples of the file joined to that job (above). The samples were already timestamped and reach the report job as the `stats-<job>` artifact. Gauge `ci.step.idle_s{job, step}` is sent for steps over 30 s.

**`CI_TEST`**, one row per slow or failed test of a weighted stage (`RUN_ID, JOB, STAGE, UNIT, SUITE, TEST`): `MS, OUTCOME` (`ok` or `failed`), `BASIS`. `UNIT` is the same unit as in `CI_UNIT` (`crate-wf`, `crate-t3-serve/replay-...`), `SUITE` the libtest binary (`flow`, `lib`, `integration`) or the vitest file, `TEST` the libtest path or the vitest `suite > test`. Stable libtest prints no test time, so nothing runs twice and no flag changes (a changed command would move the task hash): `wf ci run` reads the output it already forwards to stderr and stamps each result line as it arrives. `BASIS` says how far to trust `MS`:

| `BASIS` | Meaning |
|---|---|
| `serial` | the target runs `--test-threads=1` (`cargo-integration*`, `cargo-e2e*`, `cargo-verify-deployed`, `replay-*`): the time since the previous result is the test's own |
| `gap` | tests run in parallel: the time since the previous result of the same project (or since its binary started). It is the quiet stretch before the result, not the test's own time: a fast test that finishes after a long one's start shows that stretch, and the slow one that finishes right after shows almost none, so the test it names is unreliable (not a lower bound). A `gap` row is never a gauge, and an unknown start (a result before any `Running` line) reads 0 |
| `reported` | the runner printed the time (`<1.250s>` from `--report-time`, or a vitest `12ms`), exact |

Passing tests under 250 ms are not rows (a crate has thousands); every failed test is, until a later call of the stage passes it (that row replaces it). A task Nx replayed from its cache has no rows (its output is old), the output of a failed test's `---- name stdout ----` section is not read, and the same title twice in one file keeps the failed or longer one. Nx's `project: ` prefix is the only handle on a line, so two targets of one crate running at once share a stream: their rows can carry the wrong suite or time. A test of 10 s or more is also the gauge `ci.test.duration_s{stage, unit::test}`, a row of `CI_METRIC`. The rows are job-local and the report job's `wf ci db merge` folds them in, like `CI_UNIT`. A vitest line carries its time only when the reporter prints it (the default prints one line per file, `verbose` one per test); `--reporter=json` is not wired, since the commands are the packages' scripts and a changed script moves the Nx hash.

What the slowest tests of a crate are:
```sql
SELECT UNIT, SUITE, TEST, MS, BASIS FROM CI_TEST WHERE UNIT = 'crate-deploy' ORDER BY MS DESC LIMIT 10;
```
and which test got slower than its median (a trend per test: `SELECT TEST, RUN_ID, MS FROM CI_TEST WHERE TEST = ? ORDER BY RUN_ID`).

**`CI_STEP`**, one row per step of every finished job (`RUN_ID, JOB, STEP_NO`): `STEP, STARTED, COMPLETED, DURATION_S, CONCLUSION`. `JOB` is the API job name, as in `CI_JOB`.

**`CI_JOB`** gained `QUEUED_S` (job `started_at` less `created_at`; null when it never started) and `RUNNER` (`runner_name`). `QUEUED` stays (it also counts the wait of a job cancelled while pending).

**`CI_RUN`**, one row per run (`RUN_ID`): `WORKFLOW, WALL_S` (run start to the last job's end), `RUNNER_S` (sum of job durations), `PEAK_JOBS` (most jobs running at once inside the run), `AVG_JOBS` (`RUNNER_S / WALL_S`), `QUEUE_S_TOTAL, QUEUE_S_MAX, JOBS, CRITICAL_PATH_JOB, CRITICAL_PATH_S, PARALLEL_EFFICIENCY` (`RUNNER_S / (WALL_S * PEAK_JOBS)`). Skipped jobs are left out. The Actions API does not say which job needs which, so the critical path is the chain from the last job to finish back through whichever job ended last at or before each one's start (a 2 s hand-over tolerance), joined with ` > `; `CRITICAL_PATH_S` is its first start to the last end. The report job itself is not finished when `wf ci timings` runs, so a profile covers the jobs before it.

**`CI_CACHE_EVENT`**, one row per restore or save of a cache layer of a job (`RUN_ID, JOB, STAGE, SHARD, LAYER, PHASE, TS`): `ATTEMPT, WORKFLOW, KEY_REQUESTED, KEY_MATCHED, MATCH_KIND` (`exact`, `restore-key`, `none`), `SIZE_BYTES, DURATION_MS, OUTCOME` (`ok`, `miss`, `timeout`, `error`, `skipped`), `REASON, ENTRIES, DB_ROWS, WAL_BYTES` (Nx's directory, its `cache_outputs` rows and its `-wal`; nx layer only). Written by `wf cache event` from the cache actions ([cache-layers](cache-layers.md#every-restore-and-save-is-a-row-every-miss-has-a-reason-22-nov)).

**`CI_TASK`** gained `WORKFLOW, GH_JOB, CACHE_STAGE` (`core-tests-1of3`), `ATTEMPT, RESTORED_KEY, DIR_HAS_HASH, DB_HAS_HASH` (1, 0 or null: the restored cache directory and Nx's table held the task's hash) and, for a task that ran, `MISS_REASON` and `MISS_DETAIL` (set by `wf ci db merge`). An index on `(TASK, HASH)` answers "which earlier runs executed this hash".

**`CI_CONCURRENCY`**, one row per workflow and one for `all` per reading (`RUN_ID, PHASE, TS, WORKFLOW`): `BUSY` (jobs in progress), `QUEUED`, `RUNS_ACTIVE`, `CAP` (20; `WF_CI_RUNNER_CAP` overrides), `HEADROOM` (the account's: `CAP` less all busy jobs, repeated on each row). The reading is the repository's in-progress and queued runs from the Actions API; another repository on the same account is not seen.

## In the PR comment

**The skeleton.** The comment keeps one shape from its first render to its last, so a live update replaces lines in place and nothing below them jumps (`clis/pipeline-reporting/src/domain/sections.rs` holds the headings and the placeholders). For a hosted workflow the `###` headings are always, in this order: Where the time went, Jobs, Fixed cost and the runner pool, Minutes per job, Trend, Where the idle time is, What to do, Runners during the run (a labelled pipeline) or VM during the run (an unlabelled one), Cache, Cache health, Cache problems, Slowest steps per job. A section whose data is not there yet is its heading over one fixed line, `_loading: waits for <what>_`, or a best estimate marked `so far` (the wall time of the running jobs counted up to now, the Trend table's wall cell, the jobs table's `🔄 N so far`); the real content takes that place when it arrives. A finished run never says `loading`: a section with nothing to show says `_none: <why>_`. Every job GitHub lists is a row of the Jobs table from the start (`⏸️ queued` until it starts, then `🔄 N so far`), a matrix stage's shards appear when GitHub expands them. A section that cannot apply to the workflow is absent in every render, because it is known before the run ends: Trend (not a hosted workflow, a sealed database that does not open, or no history), VM during the run on a labelled pipeline. Runners during the run is not one of them: only the report job knows `WF_CI_RUNNER_STATS_DIR`, so a live update from another job says `loading` there. What stays event-driven: the failure notices at the top (`failing now`, the failed blocks) and the collapsed `<details>` blocks at the bottom (in-runner parallelism, shard split, E2E units, cache details, cost, crates, slow steps) appear when their data does, below everything the skeleton fixes. The headline and verdict lines under the title are fixed lines too.

Each of the six hosted workflows keeps one comment on the pull request (`CI (<label>)`), edited in place by `wf ci live` and finished by `wf ci comment`. The comment is built in the report job **before** `wf ci db merge`, so apart from the Trend section below it does not query the sealed database: it recomputes the same numbers in process (`clis/pipeline/src/infrastructure/ci_telemetry.rs`) from the raw inputs the `wf ci timings|resources|concurrency` verbs read. The report job therefore downloads `ci-db-*` first and gives "Report the run" `WF_CI_LEDGERS`, `WF_CI_CORE_SHARD_KEYS`, `WF_CI_SHARD_KEYS` and `WF_CI_CLI_E2E_SHARD_KEYS`.

| Line in the comment | Source |
|---|---|
| Headline: wall, runner time, peak and average jobs at once, parallel efficiency, jobs that ran; critical path in the verdict | `ci_timings::profile` over the jobs that ran (the `CI_RUN` numbers) |
| Fixed cost table: `setup-job`, `install-test-deps` steps, the `wf-build` and `plan` jobs | `ci_timings::step_rows` (`CI_STEP`) |
| Queue wait, and a long wait with its concurrency group (workflow, shard index and key from `WF_CI_CORE_SHARD_KEYS`, `WF_CI_SHARD_KEYS`, `WF_CI_CLI_E2E_SHARD_KEYS`) | job `created_at` to `started_at` (`CI_JOB.QUEUED_S`) |
| Runner pool: repo busy / queued / headroom at plan and at report | the plan job's `CI_CONCURRENCY` start row; the end reading is taken in process |
| Runner table: vCPU and memory as sampled, CPU avg/p95/peak, iowait, memory, swap, pressure, seconds idle and saturated | the sampler's `stats-<job>.jsonl` (`CI_JOB`); cores come from the sampler, never a constant |
| In-runner parallelism: tasks at once per job and the cores they used | `ci-db-<job>/rows.sqlite` `CI_TASK` with the samples (the resource columns of `CI_TASK`) |
| Where the idle time is: the five steps with most idle seconds, their share and category; the overhead share against the median | this run's steps and the samples, recomputed as `CI_STEP` is; the median from `CI_STEP` of the last 20 successful runs |
| What to do: one line per amber or red signal | `clis/pipeline/src/infrastructure/ci_actions.rs` (`RULES`) |

**Trend** (`clis/pipeline/src/infrastructure/ci_trend.rs`) is the one section that does read the shared CI database, and the history it reads does not hold this run (the merge comes after the comment). For a hosted run (`CI_RUN.WORKFLOW` contains `+`) it shows:

| Part | Source |
|---|---|
| A one-row table: this run's wall, critical path and queue against the median of the last 20 successful runs of the same workflow, each with an arrow (up slower, down faster, right within 10%) | this run's profile; `CI_RUN` `WALL_S`, `CRITICAL_PATH_S`, `QUEUE_S_TOTAL` |
| `Longest:` the job of this run's critical path that ran longest, and its longest step (setup and post steps left out) | the run's jobs and their steps |
| One mermaid `xychart-beta` line chart of this run's workflow only, minutes, the last 20 successful runs oldest first (at least 3 runs, else no chart): the total wall time first, then one line per job for the 8 longest jobs by their median, each line its own colour (`plotColorPalette` in an `init` directive that sets no theme, so GitHub's light and dark themes both apply). Mermaid draws no legend, so a line under the chart maps each emoji colour square to its series and median. Every job instance is its own line, a matrix shard named with its shard (`core-tests (3/6)`); the 8 longest instances by their median get a line. Mermaid has no hole to leave in a line (`categories.map` over the data, no null; checked in the 11.4 source), so no instance is ever plotted as 0. The chart covers a window: the instances to draw are the 8 longest (by median) of those with a time in each of the newest 3 runs, and the window is the longest stretch of the newest runs, at least 3, in which all of them have a time. After a shard count change (`core-tests (i/3)` to `core-tests (i/6)`) the new shards are lines over the runs since the change, the total wall time is cut to the same window, and the line under the chart says `The chart covers the last N of M runs` whenever N is under M. An instance with no time in even the newest 3 runs (an old shard name, a skipped job) gets no line: the note under the chart names it. The report and budget jobs have no line either | `CI_RUN` for the total, `CI_JOB` (`JOB`, `SECS`) of the same runs for the jobs |

A successful run is one with no job whose `CONCLUSION` is `failure`, `cancelled` or null (skipped is fine), the same rule as the `wf ci db query` analyses. The tables keep no branch: only the pipeline of `dev` merges rows, so the history is dev's. The database is opened as `wf ci db query` opens it (`SUPABASE_DB_URL`, from the environment or the vault; `WF_CI_DB_FILE` names a SQLite file instead, for tests and offline replay). When it cannot be read or holds no history for the run's workflow, or the workflow is not a hosted one, the section is left out of every render and nothing else in the comment changes. A run that is still going has the section from its first render: the history chart and the median are known, this run's critical path and queue cells say `pending (median ...)`, its wall says `... so far`, and `Longest:` says it waits for the run to finish; the finished run fills the cells in place. The workflow is read from the run (`GET /actions/runs/<id>`, once per update) rather than from the profile, which only exists once the run is over. The chart and table together are about 3 KB, far under the 60,000 character cap.

Only jobs that ran, run or wait for a runner are rows; the jobs of the shared `pipeline.yml` that the caller's `stages`/`area` left out are one count under the table. The e2e units are one collapsed block with the pass and fail counts in its summary (open only when a unit failed, failing rows first). Cache health is one row per kind with the job count; `WF_CI_PUSH_GATE=off` (set for the whole pipeline) means a hosted push seeds nothing, so no `replayed-nothing` problem is raised. Stale comments of older heads and of retired labels are removed by `wf ci prune` (run after every live write); see `docs/reference/wf-cli.md`.

**Last run and This run.** Where the idle time is, What to do, Runners during the run, Cache, Cache health, Cache problems and Slowest steps per job each have a Last run and a This run half, from the first render (`ci_skeleton::blocks` and `summary_table`). Last run is the newest finished run of the same workflow with a lower run id in the sealed database (it only holds dev's rows), labelled with its commit (a link) and how long ago; it is built at once by the same builders from `CI_RUN`, `CI_JOB`, `CI_STEP`, `CI_STEP`, `CI_TASK` and `CI_CACHE_EVENT` read by run id (`clis/pipeline/src/infrastructure/ci_last_run.rs`); what the database has no rows for says `_none recorded_` (a run without a previous one: every half). This run keeps its fixed `_loading: waits for ..._` line and fills in place. Layout: a two-column table `Last run | This run` for the one summary line (overhead, runner machines, cache whole run), and under it, or alone for the other sections, two labelled blocks. Size: the comment is capped at 60 000 characters; every Last run half is cut to 2 000 characters first (`_shortened_` says so), and when the comment is still over 56 000 each shrinks to one line, so only the Last run halves give way.

**Where the idle time is and What to do** (`clis/pipeline/src/infrastructure/ci_actions.rs`). The comment is built before the merge, so like the telemetry it recomputes this run's step rows (from the jobs' steps) and `CI_STEP` (from the sampler's files); only the history comes from the sealed database. `RULES` is the one table of signal, thresholds and action, so a test reads what the comment is built from.

| Signal | Measured as | Amber / red | Lever (action) |
|---|---|---|---|
| Wall time | this run's wall against the median of the last 20 successful runs of the workflow | over 10% / 25% slower | the longest critical-path job and its slowest step; re-measure shard weights |
| Overhead share | setup + install + teardown step seconds over all step seconds of the run | over 30% / 45% | make the install a cache hit (`install-test-deps`, `nx-cache`), trim `setup-job`; never merge jobs; names the biggest category |
| Idle share | idle seconds over sampled seconds of all jobs | over 35% / 55% | raise `--parallel` of the idle step, drop the `needs` edge that holds the next stage back; names the category with most idle seconds |
| Parallel efficiency | `CI_RUN` | under 0.75 / 0.6 | drop the `needs` edge between independent jobs, re-measure the shard weights |
| Queue wait in total | `CI_RUN.QUEUE_S_TOTAL` | over 20 s / 60 s | start the heavy stages in waves so the six `core-tests` shards get runners first |
| Nx replay | the worst job's points under the median replay share that job reached in those runs (`CI_TASK`; runs with under 3 tasks of the job are left out) | over 10 / 30 points | find the changed input hash; skip the runner of a shard with nothing to run |
| I/O wait average | the worst job's `IOWAIT_AVG` | over 10% / 20% | shrink the `nx-cache` or `sccache-cache` entry, or work on tmpfs |
| Sustained pressure | the worst job's share of seconds spent in stretches of 30 s or more with memory or I/O pressure (`psiMem`, `psiIo`, `avg10`) over 20%, whichever of the two stalled longer; recomputed from the sampler's file, since `CI_JOB` keeps only the peaks, so the previous-run half has no such line | over 2% / 10% | lower `--parallel` in that job's test step (the shard count stays six); for I/O, shrink the cache entry it restores or saves |

A lone high pressure sample (a peak, as a cache restore produces) is no longer a signal: it is green unless the stall lasted. A job whose sampler wrote no memory or I/O pressure has no reading, never a zero.

A value exactly on a threshold is the better level. The categories come from the step name (first match wins): teardown (`Post ...`, `Complete job`), setup (`Set up job`, `setup-job`), cache (`nx-cache`, `sccache-cache`, cache restore or save), install (`install-test-deps`, `install-wf`, pnpm, bun, apt, playwright), e2e boot (an android, emulator, device or browser step that starts, boots or waits), test wait (a test, build, flow, e2e, integration, lint or typecheck step), other. The block needs this run's step rows with samples over them; the overhead median and the replay ceilings need a readable database with earlier runs, the wall line needs the median. Whatever is missing under "Where the idle time is" and "What to do" is a `_loading: ..._` line while the run goes on (the action lines judge the whole run, so they never run on a partial profile) and a `_none: ..._` sentence after it, and the first run after the table existed has no `CI_STEP` history (the median is `CI_STEP`, which older runs have).

## Better Stack gauges

Same record as `CI_METRIC`; labels are `scope` and `name` (see [betterstack-query-recipes](../workflow/betterstack-query-recipes.md)).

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
SELECT MISS_REASON, COUNT(*) AS tasks, ROUND(SUM(MS) / 1000.0) AS seconds FROM CI_TASK WHERE OUTCOME = 'ran' AND MISS_REASON IS NOT NULL GROUP BY 1 ORDER BY seconds DESC;
SELECT RUN_ID, JOB, STAGE, SHARD, LAYER, PHASE, OUTCOME, REASON FROM CI_CACHE_EVENT WHERE OUTCOME IN ('error', 'timeout') ORDER BY TS DESC LIMIT 20;
```

### Fixed overhead share per job

How much of each job is setup that every runner pays. The step patterns are what the hosted jobs run before and after their own work; edit them when the setup steps change.

```sql
SELECT j.JOB, COUNT(*) AS runs, ROUND(AVG(j.SECS)) AS job_s, ROUND(AVG(o.overhead_s)) AS overhead_s,
       ROUND(100.0 * SUM(o.overhead_s) / SUM(j.SECS), 1) AS overhead_pct
FROM CI_JOB j
JOIN (SELECT RUN_ID, JOB, SUM(DURATION_S) AS overhead_s FROM CI_STEP
      WHERE STEP IN ('Set up job', 'Complete job') OR STEP LIKE 'Run actions/%' OR STEP LIKE 'Run ./.github/actions/%' OR STEP LIKE 'Post %'
      GROUP BY RUN_ID, JOB) o ON o.RUN_ID = j.RUN_ID AND o.JOB = j.JOB
WHERE j.CONCLUSION = 'success' AND j.STARTED > 0
GROUP BY j.JOB ORDER BY overhead_pct DESC;
```

A job whose `overhead_pct` is high and whose `job_s` is short is a candidate to fold into a neighbour (it costs a runner slot and a fixed cost for little work). The slowest steps by name:

```sql
SELECT JOB, STEP, COUNT(*) AS n, ROUND(AVG(DURATION_S)) AS avg_s, MAX(DURATION_S) AS max_s FROM CI_STEP
WHERE DURATION_S >= 5 GROUP BY JOB, STEP ORDER BY AVG(DURATION_S) * COUNT(*) DESC LIMIT 30;
```

### In-runner saturation: is `--parallel 4` right?

```sql
SELECT JOB, COUNT(*) AS runs, MAX(CORES) AS cores, ROUND(AVG(CPU_AVG)) AS cpu_avg, ROUND(AVG(CPU_P95)) AS cpu_p95, ROUND(MAX(CPU_MAX)) AS cpu_max,
       ROUND(MAX(PSI_CPU_MAX), 1) AS psi_cpu, ROUND(MAX(PSI_MEM_MAX), 1) AS psi_mem, ROUND(MAX(PSI_IO_MAX), 1) AS psi_io,
       ROUND(100.0 * MAX(MEM_PEAK_MB) / MAX(MEM_TOTAL_MB)) AS mem_peak_pct, MAX(SWAP_PEAK_MB) AS swap_mb,
       ROUND(100.0 * SUM(IDLE_S) / SUM(DURATION_S)) AS idle_pct, ROUND(100.0 * SUM(SATURATED_S) / SUM(DURATION_S)) AS saturated_pct
FROM CI_JOB WHERE SAMPLES IS NOT NULL GROUP BY JOB ORDER BY saturated_pct DESC;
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
SELECT TASK, COUNT(*) AS runs, ROUND(AVG(MS) / 1000.0, 1) AS avg_s, ROUND(AVG(CORES_USED), 2) AS cores_used, ROUND(AVG(CONCURRENT), 1) AS together,
       ROUND(AVG(CPU_AVG)) AS cpu_avg_seen, ROUND(MAX(MEM_PEAK_MB)) AS mem_peak_mb
FROM CI_TASK WHERE CORES_USED IS NOT NULL GROUP BY TASK ORDER BY SUM(MS) DESC LIMIT 20;
```

A task that uses under 1 core while `together` is 1 is serial work another task could share the runner with.

The runner behind a job name (the join between the two naming schemes):

```sql
SELECT j.JOB, r.JOB AS stats_job, r.CPU_P95, r.MEM_PEAK_MB FROM CI_JOB j JOIN CI_JOB r ON r.RUN_ID = j.RUN_ID AND r.RUNNER = j.RUNNER
WHERE j.RUN_ID = '<run id>' ORDER BY j.JOB;
```

### Cross-runner concurrency timeline vs the 20 cap

Concurrent jobs per minute across all runs of the last day, from the jobs' own intervals (`CI_JOB.STARTED` to `STARTED + SECS`; a job counts in every minute it overlaps). It sees the jobs of every run whose report job ran `wf ci timings`.

```sql
WITH RECURSIVE m(minute) AS (
  SELECT (CAST(strftime('%s', 'now', '-1 day') AS INTEGER) / 60) * 60
  UNION ALL SELECT minute + 60 FROM m WHERE minute < CAST(strftime('%s', 'now') AS INTEGER)
)
SELECT datetime(minute, 'unixepoch') AS at, COUNT(j.JOB) AS busy, 20 - COUNT(j.JOB) AS headroom
FROM m LEFT JOIN CI_JOB j ON j.STARTED > 0 AND j.STARTED < m.minute + 60 AND j.STARTED + j.SECS > m.minute
GROUP BY minute ORDER BY minute;
```

How often the cap bound (wrap the same CTE):

```sql
WITH RECURSIVE m(minute) AS (
  SELECT (CAST(strftime('%s', 'now', '-7 day') AS INTEGER) / 60) * 60
  UNION ALL SELECT minute + 60 FROM m WHERE minute < CAST(strftime('%s', 'now') AS INTEGER)
), per_minute AS (
  SELECT minute, COUNT(j.JOB) AS busy FROM m LEFT JOIN CI_JOB j ON j.STARTED > 0 AND j.STARTED < m.minute + 60 AND j.STARTED + j.SECS > m.minute GROUP BY minute
)
SELECT MAX(busy) AS peak, SUM(busy >= 20) AS minutes_at_cap, SUM(busy >= 16) AS minutes_near_cap, SUM(busy > 0) AS minutes_active FROM per_minute;
```

The live readings (what the API said when a run started and ended, including queued jobs the interval table cannot see):

```sql
SELECT datetime(TS, 'unixepoch') AS at, RUN_ID, PHASE, BUSY, QUEUED, RUNS_ACTIVE, HEADROOM FROM CI_CONCURRENCY WHERE WORKFLOW = 'all' ORDER BY TS DESC LIMIT 50;
```

A `QUEUED` above 0 with `HEADROOM` 0 is the cap binding. A `QUEUED` above 0 with headroom left is GitHub's own start delay, not the cap.

### Queue wait by hour

```sql
SELECT strftime('%Y-%m-%d %H:00', STARTED, 'unixepoch') AS hour, COUNT(*) AS jobs, ROUND(AVG(QUEUED_S), 1) AS avg_wait_s, MAX(QUEUED_S) AS max_wait_s, SUM(QUEUED_S > 30) AS over_30s
FROM CI_JOB WHERE STARTED > 0 AND QUEUED_S IS NOT NULL GROUP BY hour ORDER BY hour DESC LIMIT 48;
```

### Runner-seconds per workflow

```sql
SELECT WORKFLOW, COUNT(*) AS runs, ROUND(SUM(RUNNER_S) / 3600.0, 2) AS runner_hours, ROUND(AVG(RUNNER_S)) AS avg_runner_s, ROUND(AVG(WALL_S)) AS avg_wall_s,
       ROUND(AVG(PEAK_JOBS), 1) AS avg_peak_jobs, ROUND(AVG(PARALLEL_EFFICIENCY), 2) AS efficiency, ROUND(AVG(QUEUE_S_TOTAL)) AS queue_s
FROM CI_RUN GROUP BY WORKFLOW ORDER BY runner_hours DESC;
```

Where a workflow's runner-seconds go, by job:

```sql
SELECT p.WORKFLOW, j.KIND, COUNT(*) AS jobs, ROUND(SUM(j.SECS) / 3600.0, 2) AS runner_hours, ROUND(AVG(j.SECS)) AS avg_s
FROM CI_JOB j JOIN CI_RUN p ON p.RUN_ID = j.RUN_ID WHERE j.STARTED > 0 GROUP BY p.WORKFLOW, j.KIND ORDER BY runner_hours DESC;
```

The runs furthest from ideal parallelism, and what holds them back:

```sql
SELECT RUN_ID, WORKFLOW, WALL_S, RUNNER_S, PEAK_JOBS, ROUND(PARALLEL_EFFICIENCY, 2) AS efficiency, CRITICAL_PATH_S, CRITICAL_PATH_JOB FROM CI_RUN ORDER BY PARALLEL_EFFICIENCY LIMIT 20;
```

Low efficiency with a `CRITICAL_PATH_S` close to `WALL_S` is a serial chain (shorten or split its slowest link); low efficiency with a long chain of short jobs is fixed overhead (fold them).

Which steps leave the CPU idle, and in which runs (the cheapest recoverable seconds):

```sql
SELECT STEP, COUNT(*) AS runs, ROUND(AVG(IDLE_S)) AS idle_s, ROUND(AVG(DURATION_S)) AS duration_s FROM CI_STEP GROUP BY STEP ORDER BY SUM(IDLE_S) DESC LIMIT 20;
```

## Limits worth knowing

- Samples are 5 s apart: a task shorter than that sees one sample, so `CPU_AVG` is a coarse number for it.
- The resource columns of `CI_TASK` exist for jobs whose database reached the report job (`ci-db-<job>` artifact) and whose Nx ledger recorded intervals; a job that ran before the intervals existed has `STARTED_MS` 0 and no row.
- `CI_TEST` is written when the stage's Nx run ends, so a shard cancelled while hung leaves no test rows; the run's last printed `test ... ok` line in the job log is then the nearest evidence of which test it was in. A process a test leaves running can hold Nx's output open: the capture stops waiting 2 s after Nx exits.
- `CI_STEP` has no sampler columns for a step the sampler's file does not cover (a job with no `stats-<job>` artifact, or a step that ended before its first sample) and none at all before the report job that carries it ran; a step's seconds are whole (the API's timestamps), the samples' coverage is not.
- The 20-job cap is an account limit; `CI_CONCURRENCY` and the interval timeline see this repository only.
- A job cancelled while pending ran 0 s: it is in `CI_JOB` with `STARTED` 0, and in no timeline.
- The tables of the earlier layout (`NX_TASKS`, `CI_JOBS`, `CI_JOB_RESOURCES`, `CI_TASK_RESOURCES`, `CI_STEPS`, `CI_STEP_RESOURCES`, `CI_RUN_PROFILE`, `CI_DASHBOARD_SUGGESTIONS`, `CI_UNITS`, `CI_TESTS`, `CI_COMMANDS`, `CI_CACHE_EVENTS`, `CI_METRICS`, and the app measurements' `APP_FRAME_METRICS`, `APP_REACT_METRICS`, `APP_SCREEN_COMMITS`) are dropped by the stores' `m0003_drop_legacy` (`ci-store`) and `m0002_drop_legacy` (`perf-store`) migrations when a database is opened; their rows are not carried over, so a query by an old name fails.

## One catalogue, two sinks

Every CI gauge is named in `clis/wf-bucket/src/domain/ci_metric_catalog.rs` (name, unit, what its two labels hold, which verb sends it); `Gauges::set` refuses a name the catalogue lacks and says so as a `ci.metrics.unknown` event, and a flow test fails when a gauge name appears in the sources without an entry or the other way round. `Gauges::send` gives a batch to two `MetricsSink` adapters: `LocalDbSink` (rows of `CI_METRIC` in the job's own database, written even when the metrics source is down or unconfigured) and the Better Stack OTLP sink.
