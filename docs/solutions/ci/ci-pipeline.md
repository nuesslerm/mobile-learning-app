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

Pushing to `dev` runs one workflow, `.github/workflows/ci-compiled-graph.yml`, on GitHub-hosted runners. It is written by hand and never lists a test: `wf ci plan jobs` decides on each push which jobs start and what each one runs. `actionlint` checks it (`wf check --budget`).

On 16 Dec 2026 the owner removed every other workflow: no scheduled, manual or sometimes-running job is left, and they come back only when needed. What stays besides it: `e2e-tests.yml` (the one workflow it calls, for the browser, Android and web-export jobs) and the CI Observatory workflows `ci-dashboard.yml` (called after `ci-report`, so a published page holds its own run or the job fails; it publishes the dashboards of the app, built alone by `mla-tamagui:export:dashboards` behind a Microsoft sign-in, with the JSON files they read: `wf ci db runs` and `wf ci db report` export them from the CI database, the sealed SQLite on `refs/wf/state`) and `ci-dashboard-pr.yml`. The composite actions they use are under `.github/actions/`.

## Shape of a run

- A target is one thing a package can do (build, check, test). CI runs a target only when no earlier pass has the same input hash. `wf ci plan jobs`, in the `setup` job, hashes every target before anything is built, asks the shared store which hashes it holds and leaves those out; `plan.json` names the rest with hash and reason, and the others under `saved`. There is no base commit and no commit tag. A store that cannot answer fails the planning; a store its spending stop switched off means everything runs. This needs every input known up front: no target may read another target's output (a test of a built binary lists what the build reads), and every planned target must be cached.
- The targets left are packed into jobs of about five minutes, at most 40 at once (`clis/pipeline/src/domain/jobs.rs`): longest first, a package's targets together when they fit, small packages sharing a job. A browser job takes 85 s longer to set up than a `tests` job, so it carries that much less work and both end together. A target is priced at the median of its earlier runs, one never measured at 30 s. A target that needs the machine to itself (`parallelism: false`) runs with nothing beside it.
- Runs of a branch queue (`concurrency`, never `cancel-in-progress`): the one that runs finishes, records its rows and publishes the dashboard, and of the pushes that wait only the newest starts, with every pass of the run before it already saved. Until 2026-12-30 a newer push cancelled the older runs: with a push every four minutes, 15 runs in a row ended without a result.
- There are three groups of jobs, by what must be built first: `tests` (nothing), `browser` (after `web-export`) and `android` (after `eas-android`, one job because there is one device). Each group waits only for its own build, inside the job: the two build jobs start beside `setup` and the browser and Android jobs right after the plan, each prepares its machine first and then waits for the artifact it needs (`.github/actions/await-artifact`), so preparing and building overlap. `web-export` always runs (unchanged sources replay); `eas-android` publishes only when the plan has an Android test. A job is named by its group and place, `tests 3/12`; `WF_CI_JOB_NAME` holds that name, so the rows of the CI database and the resource samples name their job.
- The web export keeps what Metro transformed for the next run (`.github/actions/transform-cache`, in the Actions cache, by what transforms a module: the lockfile, the patches, the Babel and Metro configs), so only changed files are transformed again. `frontend/mla-tamagui/scripts/finish-web-export.mts` then drops the copies Expo writes of each page for every way to name its route groups.
- A target declares the tools it needs (`metadata.tools`: `browser`, `references`, `java`, …) where it is defined, and a job installs only what its targets declare (`.github/actions/install-test-deps`).
- Every check and test is fully declared, or `wf ci plan jobs` and `wf run` refuse and name it: its `metadata.suite` (CI runs it) or `metadata.local` (the reason CI does not), its `inputs`, and for a suite its `tools` (an empty list when it needs none) and a `language:` tag. There is no exception list (`clis/wf-run/src/domain/declared.rs`).
- The same check refuses a target whose own `inputs` search the whole repository (`{workspaceRoot}/**/…`): every matching edit anywhere would rerun it. What has to read that much uses a named input of `nx.json` (`everyFile`, `everyScript`, `envDefaults`, `buildGraph`), so the list of such readers stays short and in one place.
- It also refuses a pattern `{projectRoot}/<folder>/…` when another package lives in that folder, as every feature of the app does: a file belongs to the innermost package,
  so such a pattern matches nothing and the target replays its old pass. Write `{workspaceRoot}/<path>/…` instead.
- A job runs `wf ci run --job <name> --plan plan.json`. A target another job passed meanwhile is replayed. A test that failed and then passed in one job is flaky and fails the job.
- `setup` builds `wf` alone; the binaries beside it (`wf mimic`, `wf t3`, …) are built where a target needs one. It uploads `wf` before it plans, and it is the job that checks the lockfile against the supply-chain policies: the jobs after it install with `trustLockfile`.
- Jobs clone the full history without file contents (`filter: blob:none`): `mla-registry` reads `git log -- registry/`, so a shallow clone fails.
- `E2E-Fresh: browser|android|all` in the commit message runs those tests although they passed.
- `ci-report` compares the run with its plan (`wf ci plan report`): expected and actual seconds of each job, and under `hashedDifferently` each target that read something the plan did not see, because its pass would never be found.
- `ci-report` writes the run's telemetry. The pull request gets one comment, a link to the CI dashboard (`ci-dashboard-pr.yml`), and no job writes another; `ci-gate` is the one job that is red when any other is.
- The CI database is one SQLite file sealed with `CI_DB_KEY` on the state ref (`ci/ci-db.sealed` of `refs/wf/state`; it replaced the Neon and Supabase Postgres copies on 18 Dec 2026, whose traffic overran both free plans). `ci-report` is its only writer (`wf ci db merge` downloads it, merges the run's job files, drops rows older than 14 days and the command lines, pushes it); the setup job, the comment and the dashboard only read it. An overlapping run that loses the push fetches again; a lost update is filled by the next run's merge. The dashboard workflow publishes each billed cache provider's month-to-date verdict to the `CACHE_BUDGET` table of that database (`wf ci cost --publish`); every job reads it once. When a provider in the job's store list reached its cap (`caps` in `clis/blob-cache/data/store-prices.json`), the whole shared cache is off for that job, so reads and writes never move to another provider; the job names the provider in `stoppedProviders` of its `cache.session.finished` record. An unreadable or stale (over 3 days) table stops nothing.

## The review

The `review` job has a model read the code pushed since the last finished run and posts what is new on the open `dev → main` pull request, each finding on its line (`wf ci review`, package `clis/push-review`).

- It is advisory. Neither `ci-gate` nor `ci-report` waits for it, and when it fails the run stays green.
- `plan` starts at the commit of the last finished run, so the pushes a waiting run replaced are read too. Documents, lock files, fixtures and generated code are left out; a push without other code installs nothing and asks nobody.
- `ask` puts at most six questions of 40 KB to the `judge:text` ladder of an `rca-service` the job starts for itself. A question takes 2 to 4 minutes.
- The model has tools, in a folder outside the checkout (inside it `opencode` took minutes to read the partial clone). So the step that runs it holds no credential: the pull request token is only in the steps before the service starts and after it stops, and the checkout keeps none.
- `post` only creates. Each finding carries a hidden fingerprint of its file, its rule and the code of its line, and one that an earlier review holds is skipped, also when the line moved or the model words it differently.
- The rules are in `clis/push-review/src/domain/prompt.md`. A change to them is benchmarked first, on a diff with known violations and on a real push.

## What no longer runs in CI

No workflow builds or deploys an image, runs the real agent CLIs, records cassettes or reference servers, probes ACP backends, audits CI, syncs the tailnet ACL, mirrors repository context to a Gem, or starts a run from a commit tag. Those capabilities that stay in `wf` (`wf ship build`, `wf mimic capture`, `wf mimic track`, `knowledge index`) are run by hand.

## The local gate

`wf check --staged` (lefthook pre-commit) runs `wf run` over the staged files: lint, clippy and unit tests of the packages they belong to, and the type check of every package that reads them. The rest runs in CI. What passed before with the same inputs is replayed, from the store CI uses. A red hook is the failure to fix, never to bypass.

Related: `cache-layers.md`, `parallelism-telemetry.md`, `proven-work-skip.md`.

## Run the same thing by hand

`wf run <package> [test|build|check]` runs a package's targets and replays what passed before; `wf run --changed` does it for what your change reaches, `--plan` only lists it. `wf run <package>:<target>` runs one exact target, several in one call; the workflows, the git hooks, the postinstall and the `wf` commands that need a build (`wf test backends up`, `wf test prepare --web`, `wf ship eas`) all build this way, so each shares one cache. `wf test deployed` checks the deployed services.
