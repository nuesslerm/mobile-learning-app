---
title: "The CI pipeline: ci-compiled-graph.yml, the only CI workflow"
date: 2026-12-16
category: ci
module: ci-pipeline
problem_type: workflow_issue
component: development_workflow
severity: high
applies_when:
  - "A push to dev, a red CI run or a change to the pipeline"
tags: [ci, nx-cache, runner, compiled-graph]
---

# The CI pipeline

Pushing to `dev` runs one workflow, `.github/workflows/ci-compiled-graph.yml`, on GitHub-hosted runners. It is generated from the Nx task graph and `clis/pipeline/data/ci-task-costs.json` by `wf ci layout --emit`; edit those, never the YAML (`wf check --ci-graph` fails on drift).

On 16 Dec 2026 the owner removed every other workflow: no scheduled, manual or sometimes-running job is left, and they come back only when needed. What stays besides it: `e2e-tests.yml` (the one workflow it calls, for the browser, Android and web-export jobs) and the CI Observatory workflows `ci-dashboard.yml` (its own push trigger on `dev`, never a schedule; it waits for the push's `clis` build, then `wf ci observatory` reads the CI database (the sealed SQLite on `refs/wf/state`) into `ci-lanes.v1.json`: per lane the shard count, the slowest shard job against the 300 s target, setup against work seconds, sccache and Nx hit rates, oversized units and units whose weight moved from their last run; `wf ci db dashboard` and `report` read the same file) and `ci-dashboard-pr.yml`. The composite actions they use are under `.github/actions/`.

## Shape of a run

- `setup` plans the run (`wf ci plan setup`): which tests have not passed yet and how many shards each lane needs for them.
- The lane jobs run the tests: `rust-checks`, `rust-flow`, `node-checks`, `node-flow`, `integration`, `cli-e2e`, `browser`, `android`, `web-export`, and `eas-android` (the EAS Update the Android tests load). A lane is a distinct set of Nx tags. Its shard count is its units' measured seconds (the pinned `shard-weights.json`) over what one shard finishes in `SHARD_TARGET_S` (150 s): twice that under `--parallel 4`, once for the serial integration and e2e kinds (`deal_lane` in `test_plan.rs`). An unmeasured unit is priced at the lane's default and an oversized one is only reported: every shard pays about 100 s of setup, so no unit gets a machine to itself. Each shard job's env sets `WF_CI_JOB_NAME` to its job name (`node-flow 3/7`), so `CI_UNIT`, `CI_TEST` and `CI_TASK.SHARD` rows name their shard and its sampler file names its job.
- A test gets a job only when no earlier pass has the same input hash. `wf ci plan setup` hashes every test before anything is built, asks the shared store which hashes it holds, and leaves those out; `plan.json` names the rest with hash and reason, and the others under `saved`. There is no base commit and no commit tag. A store that cannot answer fails the planning; a store its spending stop switched off means everything runs. This needs every input known up front: no target may read another target's output (a test of a built binary lists what the build reads), and every planned target must be cached. The shard report warns about a target whose job hash differs from the planned one, because its pass would never be found. `E2E-Fresh: <platform>` in the commit message still forces the device tests.
- Shard jobs clone the full history without file contents (`filter: blob:none`; `mla-registry` reads `git log -- registry/`, so a shallow clone fails), and install Playwright, opencode and bun only when `data/test-needs.json` says their units need them.
- `ci-report` writes the run's telemetry and the pull request comment; `ci-gate` is the one job that is red when a lane is.
- Every test replays through the Nx cache (`wf cache --help`); a task whose inputs hash like an earlier pass replays it.
- A lane is the only classification of work: shard weights, the shard report (`wf ci plan shard-weights --report --plan`), run scopes and the observatory all name it, and a CI row labelled by a stage from before lanes (`flow-tests`) names none. A job is one lane shard; lanes that share a toolchain stay separate jobs so each keeps its own time limit and weights.
- The CI database is one SQLite file sealed with `CI_DB_KEY` on the state ref (`ci/ci-db.sealed` of `refs/wf/state`; it replaced the Neon and Supabase Postgres copies on 18 Dec 2026, whose traffic overran both free plans). `ci-report` is its only writer (`wf ci db merge` downloads it, merges the run's job files, drops rows older than 14 days and the command lines, pushes it); the setup job, the comment and the dashboard only read it. An overlapping run that loses the push fetches again; a lost update is filled by the next run's merge. The dashboard workflow publishes each billed cache provider's month-to-date verdict to the `CACHE_BUDGET` table of that database (`wf ci cost --publish`); every job reads it once. When a provider in the job's store list reached its cap (`caps` in `clis/blob-cache/data/store-prices.json`), the whole shared cache is off for that job, so reads and writes never move to another provider; the job names the provider in `stoppedProviders` of its `cache.session.finished` record. An unreadable or stale (over 3 days) table stops nothing.

## What no longer runs in CI

No workflow builds or deploys an image, runs the real agent CLIs, records cassettes or reference servers, probes ACP backends, audits CI, syncs the tailnet ACL, mirrors repository context to a Gem, or starts a run from a commit tag. Those capabilities that stay in `wf` (`wf ship build`, `wf mimic capture`, `wf mimic track`, `knowledge index`) are run by hand.

## The local gate

`wf check --staged` (lefthook pre-commit) runs lint, unit and affected typecheck; flow tests run in CI. A red hook is the failure to fix, never to bypass.

Related: `cache-layers.md`, `shard-weights-and-overlapping-runs.md`, `parallelism-telemetry.md`, `proven-work-skip.md`.
