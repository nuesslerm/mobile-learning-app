# The perf-store and ci-store models on real data (issue 127, U1)

Read on 2026-12-09 from an unsealed copy of the CI ledger on the state ref (`wf ci db query "vacuum into ..."`), plus `wf perf history --sync` (17 hosted rows the ledger lacked), plus one local run. Counts are rows; "null" counts null or empty text.

## Audit: every model is a record, a binding and a Zod schema

All 6 perf tables, all 13 CI tables (the issue says 12; `WF_USAGE` makes 13), the 5 derived CI records and the report types already existed as a Rust record, a ts-rs binding and a generated schema. No crate changed, so no version bump or release. What was missing was proof on real data; the tests added are:

| Where | What it proves |
| --- | --- |
| `dbs/ci-store/ts/src/schema/__tests__/realRows.test.ts` | 16 models parse real exported rows with no field dropped; null/placeholder shapes of real tasks and jobs; the 2 empty models (`HealthReport`, `CiMetric`) |
| `dbs/ci-store/tests/real_rows.rs` | the same rows read and write back through the Rust records; real tasks and jobs/steps stored in a store and read back, derived records completing task rows |
| `dbs/perf-store/ts/src/schema/__tests__/realPerfReport.test.ts` | a `wf perf report --json` over real runs parses as envelope, document, summary, run, frames, metric series, regression, trend point, profile sample, journey report |
| `dbs/perf-store/tests/real_data.rs` | the same document round-trips through `PerfReportDocument`; the real runs are stored and read back |

Fixtures: `dbs/ci-store/ts/src/testing/real/ciRows.json` (2 rows per table, derived records are projections of the exported task/job/step rows, `CiJobHitRate` is the store's own SQL over the last 20 runs) and `dbs/perf-store/ts/src/testing/real/perfReportDocument.json`. Edits: the repo owner became `owner/repo` in two URL fields; the report `source` (a local path) became `clis/app-bench/history.sqlite`.

No real row exists for `HealthReport`, `CiMetric`, `Span` (`SpanRow`) and `ResourceSummary`: those schemas are proved on a built row only, and the tests say so.

## Volumes and windows

| Model | Rows | Window | Notes |
| --- | --- | --- | --- |
| CiRun | 121 | 12-08 to 12-09 | one per workflow run |
| CiJob | 3191 | 12-08 to 12-09 | 2082 skipped, 823 success, 57 failure, 17 cancelled, 211 placeholders |
| CiStep | 16855 | 12-08 to 12-09 | 3160 skipped |
| CiTask | 2225 | 12-08 to 12-09 | 885 hit, 1340 ran (1084 passed) |
| CiCommand | 51131 | 12-08 to 12-09 | 9 categories, `other` 12629, `cache` 11639, `setup` 8645 |
| CiCacheEvent | 1162 | 12-08 to 12-09 | 5 layers, 4.2% miss; `phase` is always `restore` (no save events) |
| CiUnit | 1599 | 12-08 to 12-09 | 767 ran, 634 hit, 198 failed |
| CiTest | 7517 | 32 runs | 5717 reported, 1760 gap, 1 serial basis; 39 failed |
| CiConcurrency | 45745 | 11-20 to 12-05 | an older window than every table above, no row for the 121 runs |
| TestResult | 45168 | 11-19 to 12-05 | integration 31k (14.7k fail), android 7.5k, browser 6.4k, flow 182 |
| WfUsage | 234845 | 11-19 to 12-05 | 34 commands, one version, one OS |
| CiMetric, HealthReport | 0 | | empty |
| PerfRun / PerfFrames | 147 / 146 | 12-08 15:53 to 12-09 04:44 | 10 android journeys, 13 runs each (`tamil-review` 29), 30 shas, one profile; plus 1 local React run |
| PerfProfile | 6 | local run only | hosted android runs record none |
| PerfRegression | 40 | one report run | 4 metrics x 10 journeys: 27 regressed, 5 improved, 8 same |
| PerfSpan, PerfResources | 0 | | never written by any run |

The ledger also still holds the legacy tables `APP_FRAME_METRICS` (6), `APP_REACT_METRICS` (516), `APP_SCREEN_COMMITS` (4090), outside both stores.

## Fields: empty rates and ranges (fields not listed are always set)

| Model | Empty fields | Ranges and oddities |
| --- | --- | --- |
| CiRun | baseline_run_id, suggestion 76% (92 of 121) | wall 100 to 6185 s, runner 93 to 8466 s, peak jobs 1 to 8, efficiency 0.22 to 0.99 |
| CiJob | the 22 sampler columns 71% (2265); runner 66%; workflow 71%; group_key 90%; step and excerpt 98%; sha, kind, conclusion, started, queued_s 7% (211) | 211 placeholder rows have `ts` 0, `sha` and `kind` empty but sampler data (a `report` job per run); 4 cores always; mem peak 1.0 to 7.7 GB; cpu_avg 3 to 91%; `ts` is seconds |
| CiStep | idle_s, saturated_s, iowait_avg 78%; started/completed/duration/conclusion 11 rows | duration 0 to 2349 s; 136 distinct step names |
| CiTask | miss_reason, miss_detail, cores_used, concurrent, cpu_avg, mem_peak_mb 40% (every hit); cache_stage, restored_key, dir_has_hash, db_has_hash 100% | reason: `never-stored` 1329, `unknown` 11 (the 1 `seen_before` is the only hash a run executed twice); `ms` 0 to 1086 s; cores_used 0.02 to 54.7; `ts` is milliseconds |
| CiCommand | started_ms, ended_ms, outcome 10 to 11 rows | `started_ms` has second granularity; duration 0 to 2349 s |
| CiCacheEvent | stage 73%; key_requested 27%; key_matched, size_bytes 4% (the 49 misses); shard, duration_ms, reason, entries, db_rows, wal_bytes 100% | sizes 12.7 MB to 2.1 GB; match kinds exact, restore-key, none |
| CiUnit | none | 142 units, `ms` 0 to 1086 s |
| CiTest | unit 20%; suite 3% | `ms` 0 to 337 s; 1153 distinct test names |
| CiConcurrency | none | busy 0 to 46, queued 0 to 50, cap always 20; uppercase columns, `ts` seconds |
| TestResult | job_id, metro_commit, retry_reason 100%; tests_total, tests_failed 99.6% (only `flow` fills them); device, steps, screenshots, recordings, goldens_failed, timing_json 69%; sha 16% | duration 0 to 901 s; exit codes 0, 1, 124; uppercase columns, `ts` milliseconds |
| WfUsage | error 99.5% (1091 rows set) | duration 0 to 29 min; version always `0.1.0`, os always `linux` |
| PerfRun | skin 99%; boot_ms 100%; app_sha, build_id 1 row | journey_version 1 or 2; outcome always passed; one device |
| PerfFrames | none | frames 27 to 135; p50 15 to 32.5 ms; p95 16 to 48 ms; p99 16 to 97 ms; jank 1 to 34%; loop growth -13 MB to +18 MB; 7 metrics, 3 samples each |
| PerfProfile | component 33%; actual_ms, max_commits 100% | open 2 commits, reveal 7 (local run) |
| PerfRegression | none | delta -66% to +420% |

## Test runs

- Hosted seed: ledger copy (130 perf runs) plus `wf perf history --sync` (+17 rows, 26 runs without measurements). `wf perf report --json --out` exits 0 and reports 11 journey-platform pairs; `wf ci db dashboard` prints 121 runs, 356 jobs, 651 tasks, 520 frames, 2500 commands, 1279 slow steps, with `tests` and `react` empty (empty arrays).
- Local run: no device here, so `wf perf frames` did not run. `wf perf renders --journey tamil-review` ran (13 s) and printed commits; it records nothing, so it was recorded with `wf ci db record-react` under a made-up run id, `source` `ci` (there is no local source for it), and merged into a scratch copy.
- The stores were read from scratch copies in `.agents/tmp/u1/`; the sealed ledger was not written.

## What the data says for the dashboard

1. Frame percentiles are quantised to the 16 ms vsync step (p95 of 16, 30, 32, 46, 48), from 3 samples of 27 to 135 frames. A 10% threshold turns noise into verdicts: 27 of 40 are `regressed`, run-to-run variation is 22 to 33% on most journeys. Show the samples and spread, not a verdict, and a minimum of frames.
2. `dashboards` and `settings` run 16 ms p95 with 13 to 21% jank on 27 to 54 frames: the journey is too short to rank.
3. Spans, device resources and (on hosted runs) profiles do not exist yet; a trace or resource view has nothing to draw. Design those after a writer exists.
4. The CI tables cover two different windows: runs, jobs, steps, tasks and commands are 2 days old (121 runs), while test results, usage and concurrency are 3 weeks older and stop at 12-05. A single date range control will leave panels empty.
5. Mixed units: `ts` is seconds in CiJob, CiConcurrency, PerfRun and milliseconds in CiTask, CiCacheEvent, TestResult, WfUsage; read through one adapter.
6. The miss reason is `never-stored` for 99% of tasks that ran, so a "why did it miss" panel says nothing yet; per-job hit rate (replayed 17 to 100% by job) is the usable view. 65% of jobs are skipped and 211 jobs are sampler placeholders: filter both.
