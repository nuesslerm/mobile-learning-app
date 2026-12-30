---
title: Build cache layers and backends
---

# Build cache layers and backends

## Current generated CI (17 December 2026)

`ci-compiled-graph.yml` selects the shared blob driver for Nx results and compiler entries. The active CI cache profile routes reads and writes to Cloudflare R2. Cache jobs sign in to Azure only when the enabled profile includes Azure. The dashboard authenticates separately for Azure billing. The placement model uses the versioned price catalog and observed usage when a profile configures multiple providers. An explicitly required cache fails on unavailable startup or lost writes.

Local `wf` cache commands default to the same blob drivers. To select Azure Blob Storage, use an `azure://account/container/prefix` entry in the shared store profile. Nx and sccache both use that profile and its placement rules. The checkout launcher, package postinstall and Git hooks use the shared compiler bridge for their normal Rust builds. Postinstall requests one `cargo-build-release` target per executable through `wf run`. Each target restores its native release executable into `clis/target/release`. A fresh checkout builds its native launcher with `clis/wf-lazy/build.sh`, through disk sccache, to bootstrap that connection. Hosted setup downloads its pinned bootstrap before it compiles. Everything `wf run` starts gets the Nx store and the compiler bridge from it, so no caller wraps it in `wf cache`.

Setup downloads a checksum-pinned cache bootstrap. Nx restores `wf` and one executable for each package named by the external dispatch table. On a miss, the affected executable builds through blob-backed sccache. `wf check --build-cache` gates planning and publication of the `clis` artifact that downstream jobs consume. GitHub Actions caches the pnpm store and Cargo registry downloads under exact keys. Nx stores the declared Web, EAS and Vite outputs and the four e2e backends (`cargo-build-native` of rca-service, rca-exec, leetcode-backend and t3-serve) as build artifacts of their own.

`wf test deployed` restores or prepares a probe executable for each crate with `tests/deployed_verification.rs`. `wf` runs the executable against the live service on every invocation, using the expected revision for the service that owns the crate. Only the executable is an Nx cache entry.

`wf ci cost` reports blob observations separately from billed totals and estimates. Its separate placement snapshot reserves unknown free allowances; assumptions are not billing evidence. Setup collects one placement snapshot before compilation, then passes that unchanged snapshot beside the tools to every downstream job.

The R2 cost panel uses Cloudflare's rated billing-cycle usage for the total, storage, and Class A and B requests. Each rated meter carries its own coverage timestamp. Current bucket-size observations and measured transfer lower bounds still come from GraphQL. [Cloudflare Billable Usage V1](https://developers.cloudflare.com/api/billing/usage/methods/get-v1/)

Each cache layer writes one `cache.session.finished` JSON record to the CI log. It includes the run, job, outcome, duration, and store counters. For sccache, `compiler` counts compiler requests and `webdav` counts requests to the local cache server. Provider hit totals can include retention checks. The diagnostic readers also understand historical bootstrap logs. Cargo emits the CI timing summary as `cargo.build.timings`.

Each Nx batch records its task hashes, results and timings in the shard ledger. Planning records why each target runs, with the files that changed since its last pass: the plan tables of `wf ci db query`, and the CI tab of the dashboard.

| Prefix | Required retention | Verified policy |
|---|---:|---|
| `nx/` | 14 days | R2, Azure and B2 |
| `pnpm/` | 60 days | R2, Azure and B2 |
| `metro/` | 14 days | R2, Azure and B2 |
| `sccache/` | 7 days | R2, Azure and B2 |
| `probe/` | 1 day | R2, Azure and B2 |
| `meta/` | No expiry | R2, Azure and B2 |

The authenticated `cf` CLI returned the original R2 policy before replacement and the scoped policy after it. Use `cf r2 buckets lifecycle get mla-sccache` to read the current rules. Hosted cold and warm cache evidence is tracked in [issue 131](https://github.com/nuesslerm/mobile-learning-app/issues/131).

<details><summary>Historical pipelines and earlier cache investigations</summary>

The material below predates the generated CI and its required shared cache. It records earlier decisions and measurements, not current failure or routing policy.

Hosted CI stores Nx task results in Azure Blob Storage. It normally stores sccache and pnpm archives in GitHub Actions. Use `gh cache list` to inspect Actions archives and `wf ci cache-health` to check a run. `wf cache status` reports usage for the configured `blob` store.

| Layer | Caches | `wf cache` verb | `blob` prefix | `blob` lifetime |
|---|---|---|---|---|
| Nx | whether a task runs, and its declared `outputs` (Rust verdicts, lint, typecheck, the web export) | `wf cache nx` (the loopback shim `wf run` and `wf ci run` start) | `nx/` | 14 days |
| sccache | Rust compile output of cargo runs in the sandbox and in CI jobs (not inside the Docker builds) | `wf cache sccache` | `sccache/` | 7 days |
| pnpm store | downloaded npm packages | `wf cache restore pnpm`, `wf cache save pnpm` | `pnpm/` | 60 days |
| Metro and tsc state | the Metro transform cache and the `tsc` build info, one tarball | `wf cache restore metro`, `wf cache save metro` | `metro/` | 14 days |

Docker builds use BuildKit on the hosted ARM64 runner. The registry keeps complete images under `nx-<input-hash>` and layer caches under `docker.io/<namespace>/<image>:buildcache`. T3 and Orca compile dependencies in a cargo-chef layer and compile the service in a later layer. Both stages use sccache with a disk cache mounted in BuildKit and Azure Blob configured through workload identity in eligible CI builds. The cached compiler output is architecture-specific. The Azure Nx cache stores task results separately.

A Rust service that has its own Cargo workspace (`backend/<service>/Cargo.toml` and `Cargo.lock`; reporting-service so far) has its own dependency versions and its own image hash: a change to its manifest or lockfile redeploys that service only. Its `.cargo/config.toml` points `target-dir` at `backend/target`, so compiled dependencies are reused across the services in the sandbox and on the runner; cargo keeps two versions of a crate side by side.

## Rules

- A cached Nx target that writes files lists them in `outputs`; one that only passes or fails lists none. `frontend/libraries/build-graph` (`targets.test.ts`) fails on a cached target that is neither a known verdict nor a declared file writer.
- Nx restores declared outputs on an exact input hash. Cargo builds reuse individual compiler results through sccache. The native RCA build targets each stage their package executable. Integration tasks depend on both targets and hash the executables they run.
- Vite packages use a single build command that writes a clean package `dist`. The workspace infers its Nx output and hashes the effective Vite environment. Hosted dashboard and browser harness builds replay it through the blob backend. Live dashboard data is added after the bundle is built.
- The web and EAS exports are the cached Nx targets `export:web` and `export:eas`. Their keys contain the source and build environment, including Expo dotenv files. The hosted exports use the blob-backed Nx cache. `publish:eas` uploads the prepared output with `eas update --skip-bundler`. Browser shards consume the one stamped export uploaded by the web-export job.
- Invalidation is by key, never by hand: Nx by input hash, sccache by source, flags, compiler version and dependency hashes, the tarballs by lockfile and config hash; every prefix also expires by the bucket's lifecycle rule (`infra/oracle-cloud/build-cache.tf`).
- A run that cannot reach the bucket, or that is over a cap in `clis/blob-cache/data/budget.json`, goes cold, never red. Only a clean tree on `origin/dev` with pinned tools writes.
- Free-tier headroom is checked with `oci os bucket get --bucket-name mobile-learning-build-cache --namespace-name <ns> --fields approximateSize`; the Always Free Object Storage allowance is 20 GB across buckets, and 50,000 API requests a month.
- A slow live-model e2e suite is split into one Nx task per group, so a change reruns only the groups it can move. A crate lists `[package.metadata.e2e]` in its `Cargo.toml`: `groups` (a module of `tests/e2e.rs` each), `shared` (files every group reads), `src` (the crate sources the suite exercises) and `extra`, all relative to the crate dir. `tooling/nx/rust.ts` then defines `cargo-e2e-<group>` instead of `cargo-e2e` (command filtered by `<group>::`), keyed by the toolchain, `^rustProduction`, the workspace files and lockfile slice (below), and those files only; each group is planned, replayed and measured on its own. `crate-rca` has four: `ask`, `compare`, `compare_features`, `compare_capabilities`. The batch, runbook, pricing and worker sources are outside `src` because no group drives them. A new module of `tests/e2e.rs` must be added to `groups`, or it runs in no task. What each group reads is tested in `frontend/libraries/build-graph` (`crates.test.ts`).
- A Rust task (`tooling/nx/rust.ts`) is keyed by its crate (`rust`), its path dependencies (`^rustProduction`), its workspace's `Cargo.toml` and `.cargo/config.toml`, and its slice of `Cargo.lock`: `tooling/nx/cargo-lock-slice.ts`, a runtime input, hashes only the lock entries the crate's dependency closure reaches (as `wf ship` keys images), so a lockfile edit for one crate reruns the crates that build it, and a comment reruns nothing. A lockfile that does not parse, or lacks the crate, is hashed whole.
- A crate inside a pnpm package is that package's files, unless the package sets `"nx": {"cargoCrates": true}` in its `package.json`: then each of its crates is a `crate-<name>` project with `cargo-clippy` and `cargo-unit`, and the package depends on them. Nx's `targetDefaults` beat a plugin's target inputs and a named input cannot take `{input, projects}`, so the package's own `nx.targets` key `test:flow` and `test:integration` on `["cargoFlow" | "cargoIntegration", "^rustProduction", {"externalDependencies": []}]`, named inputs the plugin defines from file sets: the dir of the crate the script runs (`-p <crate>`), its workspace files and lockfile slice, its `[package.metadata.flow]`, and the package.json. The remote chat agent opts in: its TypeScript e2e tests, Dockerfiles and compose files no longer rerun its flow suite.
- What a crate's tests read beyond the crate is in its `[package.metadata.flow]`, all from the crate dir: `inputs` (files, for the flow tests), and `uses` (crates whose binaries the flow and integration tests build and run, from any workspace: their sources, path dependencies, workspace files and lockfile slice, for those tasks only, not clippy or unit). A `uses` name that is no crate stops the graph with an error naming it on stderr; `wf run` gives Nx `NX_ISOLATE_PLUGINS=false`, as a plugin worker's stderr can be lost when Nx exits. Never override a crate's `cargo-flow` inputs in a `project.json`: that replaces the plugin's list, lockfile slice and `externalDependencies: []` with the whole lockfile.
- A declared glob (`inputs`, a `uses` crate's dir, e2e group files) leaves out every crate nested under it, which is a project of its own; Nx applies a task's `!` file sets to all of them, so a nested crate the task itself names stays in.
- A split Rust flow suite declares private test modules from `tests/flow_units/<layer>/` in `tests/flow.rs`. The graph generates one `cargo-flow-<module>` target per module, with the crate’s sources and dependencies, its owning test file, `tests/flow/support/`, workspace inputs and declared external inputs. CI consumes the generated targets. A split suite has no aggregate target. The graph rejects missing module declarations, overlapping test filters and tests outside the owning modules.
- A crate with a `tests/integration.rs` has a `cargo-integration` task next to `cargo-flow`, keyed like it plus `[package.metadata.integration]` (`inputs`, `uses`; `evidence`, a coverage app name (`orca`, `t3`): the chain is planned on every push, not only when reached, because its trace bundle refreshes `docs/plans/rca-parity/coverage/<app>-evidence.json`; a missing or unreadable table is planned too, with that reason; `sources`, when set, replaces the crate's every file by the listed globs, as t3-serve does so a flow test, its Dockerfile or its compose file does not rerun the replay: `frontend/libraries/build-graph` proves every file the chain reads by a `CARGO_MANIFEST_DIR` path moves the hash).
- A slow part of an integration suite is its own task: `[package.metadata.integration.groups]` lists `<group> = { filter = "<libtest filter>", files = [...] }` (from the crate dir). `cargo-integration-<group>` runs the filter and is keyed by the crate plus its `files`; `cargo-integration` skips every filter and is keyed by none of the groups' files, and a group is not keyed by another's. `wf ci plan tests` emits the rest of the suite and one `integration-tests` entry per group, and `wf test run --shard` deals each group out as its own unit (a shard that holds only groups of a crate runs them in a call without the crate's `cargo-integration`). `crate-t3-serve` has the four recorded replay sets; a test that names a new set must be added there, and `every_recorded_set_on_disk_has_a_test_above_and_so_a_task_of_its_own` fails until it is.
- A candidate crate replays its recorded sets by feature: `[package.metadata.integration.replay] sets = [...]` on the candidate (orca-serve, t3-serve), and on each mapping crate under it `[package.metadata.integration.replay] rows = ["rpc:terminal.", ...]` (a crate that is several features names `[package.metadata.integration.replay.<feature>]` tables of `rows` and `files`, from the crate dir, as t3-core does). Each feature is the Nx task `replay-<crate>` (`replay-<crate>-<feature>`) of the candidate, running the libtest module `replay_features::<crate>::` and keyed by the candidate's wiring, its cassettes, the deps no mapping crate names and the mapping crate's own closure; `cargo-integration` skips `replay_features::`. `wf ci plan tests` emits one `integration-tests` entry per affected feature (its `replay` field holds the rows, the sets that hold them and the `wf mimic replay <set> --rows ... --gaps check` verbs it is): a changed mapping crate or a crate it depends on, all of them when the candidate's own files, cassettes or `uses` changed, and for named features with `files` only those whose files changed beside the features without files. The test file has one `feature_test!` entry per feature and a test that every row of every set is claimed.
- An integration task carries its run records in its Nx outputs, so a cache hit still has them to publish. Each integration task (`cargo-integration`, `cargo-integration-<group>`, `replay-<crate>`) runs with `WF_TEST_OUTPUT_DIR` set to a folder of its own, `.agents/tmp/test-output/<crate>/<task>/` (removed first, so a run never mixes with an older one), and lists that folder in `outputs`: the suites' `<suite>/report.json` and `<suite>/trace.json` are cached with the pass and restored on a hit. (Nx outputs must be inside the workspace, and a folder shared by tasks would be wiped by each restore, which is why the runner's temp dir and one common folder do not work.) The integration shard's `Publish the integration run bundles` step walks `.agents/tmp/test-output` for the `vm-ops-api-*`, `t3-serve-*`, `wf-mimic-*` and `orca-serve-*` suite folders and runs `wf test publish` on each, so a shard that replayed everything uploads the same `test-runs` bundles as one that ran, and `wf mimic coverage --traces` reads the full set of traces of the run. The `test:integration` scripts of the two package crates (`vm-ops-api`, `remote-chat-agent`) do the same: each sets `D="$PWD/../../.agents/tmp/test-output/<package>/test-integration"`, removes it, passes it as `WF_TEST_OUTPUT_DIR` to the cargo test run, and lists it in its `package.json` `nx.targets.test:integration.outputs`, so a replay of them publishes their `vm-ops-api-integration` and `wf-mimic-*` bundles too (`a_package_integration_script_that_sets_its_records_folder_declares_that_folder_as_an_output` in `frontend/libraries/build-graph` fails when a script and its outputs name different folders). A bundle made from a replayed task holds the record of the run that wrote the cache entry (its start time and run id are that run's). Proved by `replay.test.ts` in `frontend/libraries/build-graph`: it deletes the records, replays from the cache and finds the traces again. What only a hosted run proves: the `nx-cache` action carries the outputs between runs, and shards 2 to 5 upload a bundle.
- `frontend/libraries/build-graph` answers "which targets read this file" from one load of the graph, for the repository and for a small sample workspace (`src/testing/fixtures/sample.ts`) under the real `nx.json` and plugins. Add a case there when a target gains or loses an input: no copy of the repository, nothing runs.

## CI cache backends

Nx and sccache use `cache_drivers`. Setup and its consumers restore the pnpm and Cargo download stores from GitHub Actions cache. Setup seeds a missing store once. The reference cache uses `CACHE_BACKENDS`:

| `CACHE_BACKENDS` | Actions archive for references | Blob store selection |
|---|---|---|
| `gha` (default) | on | off (`WF_BLOB_CACHE=off`) |
| `blob` | skipped | on: the stores in `BUILD_CACHE_READ_STORES` and `BUILD_CACHE_WRITE_STORES` |
| `gha,blob` | on | on: each key's order of the stores (cost-weighted, `clis/blob-cache/data/store-prices.json`): reads take the first hit in it, a write goes to its first store |

A called workflow does not take its caller's `env`, so `e2e-tests.yml` and `ios-e2e-tests.yml` set the same two values on their job: without them the shim of `wf test run` reads the old bucket's link from the vault, every write answers 404, and `wf ci cache-health` fails the report job on `rejected-write` (28 Nov, run 46112825591).

The `blob` driver can use R2 or Hetzner Object Storage through the read and write store lists in `clis/blob-cache/src/infrastructure/stores.rs`. When `cache_drivers.sccache` is `blob`, the `wf` shim configures the compiler wrapper and the sccache directory action skips the GitHub archive.

What each layer is worth, measured on 14 Nov (run 43558013495, `docs/benchmarks/reports/2026-11-14-ci-cache-bench/evidence/2026-11-14-ci-cache-bench.md`): sccache 96 s per use for 268 MB, metro 70 s for 17 MB, nx 38 s (identical rerun) for 1 MB, the pnpm store 13 to 17 s for 705 MB (and none in the real jobs), the rust target directory 86 s for 348 MB (sccache beats it), toolchain 4 s, cargo registry 0.5 s. Together the layers kept hold about 0.6 GB: the 10 GB quota is not the constraint, key churn is.

No job can skip the pnpm install: every target, a crate's included, runs through the build engine, which is a pnpm dependency (measured 15 Nov).

| Layer | Path | Key | Restore keys | Saved when |
|---|---|---|---|---|
| sccache | `~/.cache/sccache` (`SCCACHE_DIR`; `RUSTC_WRAPPER=sccache`, `CARGO_INCREMENTAL=0`) | `sccache-<stage>[-s<shard>]-<os>-<arch>-<period>-<hash of every Cargo.lock>` (no shard part for `wf-build`) | `sccache-<stage>[-s<shard>]-<os>-<arch>-` | `wf-build` and every shard of `flow-tests`, `integration-tests`, `cli-e2e-tests` and the browser and Android e2e jobs, each its own key; exact key missed, new compiles, under 1.5 GB |
| references | `.git/modules/references` (the git objects of the two shallow parity reference clones, orca and t3code; the local-only `references/cua` reference tree is not fetched by CI; 489 MB, the bench measured 58 s to clone them) | `refs-<hash of the two pinned gitlink commits>` | none | any job that reads `references/` (`flow-tests`, `integration-tests`) after a miss; exact key only |
| pnpm | `pnpm store path` | `pnpm-<os>-<arch>-<hash of pnpm-lock.yaml>` | none | setup, exact key missed |


- The wf build checks its binary cache before restoring sccache for a rebuild. Test jobs only restore sccache when a target of theirs declares `rust`. Their keys rotate each UTC day so a different grouping of targets can seed an updated archive. Other stages use the ISO week. A partial restore seeds the job from the newest matching stage, shard, OS and architecture snapshot. A job with zero new compiles skips saving. A job also keeps the restored fallback when the lockfile hash matches and at least 90% of cacheable compiler requests hit. A changed lockfile is eligible for a new archive after fresh compiles. Read compiler hits and misses in the save summary to measure reuse. The repository shares its cache quota across layers, so growth in sccache entries can evict pnpm, Metro and Playwright archives.
- Metro's key is per input hash, not per commit: Metro and tsc key their own entries by file content, so one entry serves every commit until an input changes, and the ISO week in the key refreshes it weekly. A per-commit key would write a near-duplicate entry for each push into the shared quota. Only the `export` scope exists: nothing in the repo writes `tsc` build info into the cache directory, so the `typecheck` scope restored 0 MB in every shard and was dropped (14 Nov).
- Hosted Nx archive behavior before the Azure migration is recorded below.
- Every restore writes one line to the job summary (layer, hit, partial with the matched restore key, or miss, and the restored size), through `.github/actions/cache-summary`; a save writes its size and the decision.
- Not cached, and why: the toolchain and the cargo registry (seconds, hundreds of MB), the rust target directory (sccache wins) and the bench's Playwright control (it skipped `--with-deps`, so its 20 s is an upper bound). The pipeline itself caches Playwright's browser and the system packages' .deb files (the `chromium` action: `start` restores the `playwright-cache` and installs in the background beside the job's other setup, `join` waits for it in `install-test-deps`; key: the Playwright version of `pnpm-lock.yaml`, runner `ImageVersion`, arch; saved only when .debs and the browser were fetched; no key without `ImageVersion`), and a hit installs by dpkg with no apt mirror. A hit that fell back to the mirror is not saved again: an exact key is immutable once written, so the refreshed .deb files wait for the next Playwright version or image. The reference trees' git objects are cached by their pinned commits (the shallow clone is 56 s per job); the bench's first save of that layer raced a git auto gc, so the layer is measured on the pipeline itself (the `references` line of the job summary and the step's seconds) until the next bench run confirms it.
- Limits: the repository shares 10 GB across all caches, evicted least recently used first, and an entry unused for 7 days expires. Caches saved on `dev` are readable by runs on `dev`; `dev` is not the default branch, so `main` and pull requests do not see them and a run on `main` cannot seed `dev`.

## Cache driver configuration

Local `wf cache nx`, `wf cache sccache`, `wf run`, `wf ci run` and `wf check --staged` read `~/.config/wf/cache.json`. The following config uses the existing Azure account and the local sccache directory.

```json
{
  "nx": { "driver": "azure", "account": "mybuildcache2026" },
  "sccache": "disk"
}
```

Nx supports `local`, `azure`, and `blob`. Both Nx and sccache default to the shared blob profile from the vault. The current profile selects R2 for reads and writes. The flow harness uses `WF_CACHE_DEFAULT=local` to keep fixture caches on disk. pnpm installs from its own store.

Hosted workflow setup writes the blob configuration for both Nx and sccache to the same path the local CLI uses. The provider profile selects the enabled storage backends.


## GitHub Actions sccache pilot

The CLI core caller sets `sccache_half_day_shard: 3` in `cache_drivers` to try separate morning and afternoon UTC archives for shard 3. It can save a snapshot up to 256 MiB. It still skips a save when a fallback for the same lockfiles hits at least 90% of cacheable compiler requests.

## Integration compiler cache: R2, B2 and Azure

The backend build caller sets `integration_sccache: stores` and `integration_sccache_shards: [1, 2, 3, 4]` in `cache_drivers`. On a `dev` push, Linux x64 shards skip the GitHub archive, install sccache and hand `wf` the `blob` driver. The shard's select step sets `BUILD_CACHE_READ_STORES` and `BUILD_CACHE_WRITE_STORES` to one list: Cloudflare R2 (`mla-sccache`, `credential=r2`), Backblaze B2 (`mla-sccache`, `credential=b2`) and Azure (`azure://mybuildcache2026/sccache-cache`). The list is set only there: `wf ci preflight` in the plan job writes a probe to every store in the list and has no Azure sign-in. Each key has its own order of the three, the same on every machine: weighted rendezvous hashing of the key over the stores, each weighted by what a GB of cache costs a month on it (`clis/blob-cache/data/store-prices.json`: list prices, free tier first, a tenth of the list price kept as a floor so the cheapest never takes every key). For an 8 GB cache that is R2 first for about 93% of keys (inside its free tier, no egress charge), B2 about 5% (egress past three times its stored bytes), Azure about 3% (no free tier). A write goes to the key's first store (`placement.writeCopies`, or `WF_CACHE_WRITE_COPIES`, for more copies) and a read asks the stores in the key's order; the generation pointer is written to all three. `WF_CACHE_USAGE`, a file holding a `wf ci cost` line, weighs the stores with each provider's use this month. The run's `wf: build cache` and `wf: compile cache` lines carry a `stores` block (each store's share, calls, hits, puts, failures, bytes read and written), sent as `ci.cache.store_requests` and `ci.cache.store_bytes`.

The R2 and B2 key pairs are `BLOB_S3_{READ,WRITE}_CREDENTIAL_{R2,B2}` in the `ci-deploy` vault project. Azure uses the Nx identity's `azure/login`, which holds Blob Data Contributor on `sccache-cache`. Each bucket expires objects after seven days. A store that fails (a provider cap, a revoked key, an outage) is passed over: reads come from the stores that answer, the key's next store takes the write, and after five failed calls in a row the store is left out for the rest of the run. The report job stays green while at least one store answers, and `wf ci preflight` warns and names the stores that are down. Disk caching continues, and sccache compiles as with no cache only when every store fails.

The direct Azure driver (`integration_sccache: azure`, sccache's own multi-level chain with its workload identity) is still selectable. It reads the container named by `AZURE_SCCACHE_CACHE_CONTAINER`. The earlier `sccache-integration-pilot` container held 11 GB and its egress from GitHub runners was the cost that triggered the move.

## Azure Nx task cache

Azure Blob Storage serves individual Nx task results through the `wf` cache bridge. Nx checks its local task cache before asking Azure. Nx 23.2 defaults to `~/.nx/<workspace-id>/cache`, shared across the repository's worktrees. Set `NX_CACHE_DIRECTORY` and `NX_WORKSPACE_DATA_DIRECTORY` to fresh temporary directories when proving Azure replay. [Nx cache location](https://nx.dev/docs/kb/change-cache-location)

With the Azure driver configured, sign in once locally before running `wf`.

```sh
az login
mise exec -- wf run crate-pipeline:cargo-unit
```

The bridge obtains a short-lived Storage access token from Azure CLI on the first remote request. Fully local replays make no Azure requests. Entries use `nx-cache/v1/shared/nx/g0/<task-hash>`, one namespace for every operating system and CPU, so a Linux CI result replays on a Mac and the other way round. A task whose result depends on the platform carries it in its hash (the `platform` input of nx.json, taken by the platform-tier crates), so it never replays across platforms. Local readers need `Storage Blob Data Reader` at the container scope. The local macOS writer's Azure role allows creating entries; `wf` also checks the Git tree and toolchain pins before writing. Two matching Linux environments can share CI results. The Azure lifecycle rule deletes task blobs after 14 days.

For an Azure replay check, run the same task twice with a fresh pair of Nx directories each time. The first run on a clean `dev` checkout can seed a missing result. On the second run, look for `kind=nx hits=1` in `cache.run`. A local replay shows `requests=0` instead.

The hosted core, integration, CLI, browser, Android, and iOS E2E jobs on `dev` authenticate the Azure driver by OIDC using `AZURE_NX_CACHE_ACCOUNT` and `AZURE_NX_CACHE_IDENTITY`. The identity variable holds the public `clientId` and `tenantId` from the Azure managed identity. The iOS job signs in again after simulator setup when its early cache probe finds journeys to run. The workflow configures the `hosted` namespace. CI writes are scoped to `v1/shared/nx/*`. Azure Nx writes are conditional even after a miss, so a duplicate write preserves the first result. If Azure denies the write without identifying an overwrite, the bridge checks for the existing blob before reporting a credential failure. If Azure login fails, Nx uses the runner’s local cache and runs any misses. `wf: build cache` reports task hits, writes, and storage failures.

## Local pnpm and Rust caches

`pnpm run setup` installs the pinned sccache through mise. Cargo builds during bootstrap and pnpm postinstall use the disk cache when sccache is installed and `RUSTC_WRAPPER` is unset, unless the file selects a different compiler driver. The local `wf-lazy` launcher also uses disk sccache to build its commands when the config selects it. The same setting applies to Cargo tasks in `wf run` and `wf check --staged`, including when Nx is set to `local`. The default macOS directory is `~/Library/Caches/Mozilla.sccache`. Check reuse with `sccache --show-stats`.

Local pnpm uses the disk store at `pnpm store path`. Both local setup and hosted installs prefer cached packages and can fetch anything missing. Hosted CI restores the store before the frozen install. Cargo restores `registry/index` and `registry/cache` using a key derived from tracked lockfiles, Cargo configuration, toolchain and the public registry revision. Setup fetches all tracked Cargo lockfiles before saving a cold key. Rust compiler results use blob-backed sccache. Setup uploads this run’s CLI binaries as the `clis` artifact.

Nx derives app-runtime TypeScript flow targets from each feature's architecture layers and capabilities. Each module declares its own test files and report directory, which the blob cache restores with the task result. CI plans each target by its input hash.

## The tenancy cap

The 20 GB Object Storage cap is the tenancy's, not the bucket's: build-cache, verification-artifacts, pnpm-cache, goldens and tfstate share it, and `always-free-quota.tf` stops writes at it. On 6 Nov it was full and every cache PUT was refused with HTTP 400 `StorageQuotaExceeded`, silently (a rejected PUT only skips the entry, so runs stayed green and cold). The `wf cache guard` verb that evicted above 85 percent ran through agent-shell and vm-ops-api. It was removed with them (issue 114, O1a); `wf cache gc --evict-to <bytes>` evicts by hand. Two things keep a full tenancy loud:

- The cap is `tenancyStoredBytes` in `clis/blob-cache/data/budget.json`, and a test (`clis/blob-cache/tests/build_cache_tf.rs`) fails when it differs from `always_free_object_storage_cap_gb` in `always-free-quota.tf`. Usage is what the listings of the build-cache and verification-artifacts buckets add up to, because a bucket's own size figure lags a delete by hours and would make the next run evict again; the other two buckets count their approximate size. What the line reports as deleted is what the store confirmed, also when a delete failed half way.
- A cache write refused with `StorageQuotaExceeded` is counted in the run's `wf: build cache {...}` line as `quotaExceeded`, adds one `wf: build cache storage quota exceeded` stderr line, and shows in the `cache` block of the test run bundle. It does not cool the cache (the store is fine, only full), so read the count, not `degraded`. The CI report flags it: a headline `Object Storage full: N cache write(s) refused` and a note on the job row.

## Observability

The CI report shows Nx task replays, sccache compiler hits, and pnpm archive restores in separate columns. pnpm records exact hits, fallback restores, misses, and failures.

Every cache operation is one logfmt event (source `ci-cache`) and a few gauges on the Better Stack source that `BETTERSTACK_METRICS_HOST`/`_TOKEN` name (`wf cache --help` lists both). The store's failure reaches the event as a class and an HTTP status only (`unreachable`, `credential`, `rejected`, `quota-exceeded`), never its words. A dirty tree and a dropped put are `warn` events with the paths and counts. Gauges are best effort and bounded to two seconds. A `Reading` has two labels, so `ci.cache.requests{kind,result}` is `scope=kind, name=result`, and a one-label metric carries `all` in `name`.

### Health: what fails a run and what is guarded

`wf ci cache-health` is the last step of the report job: it reads the `ci-cache` events and `wf: build cache {..}` lines of the run's job logs and exits 1 on a degraded layer, a refused or dropped required write (the tenancy's storage quota included), writes the store acknowledged but does not hold (`seeded 7 of 10`), a drift report, or a pnpm save over 60 s. The same verdict is the "Cache health" section of the live PR comment. A disabled shim is a note and a `wf: build cache disabled for this run` line, never silent. The comment's section groups the findings: one row per kind with the number of jobs (a job whose detail differs from the others' keeps its own row, named as the exception) and one note per shim reason with its job count. Alert rules: `docs/runbooks/cache-health-alerts.md`.

Guards that keep a refusal from costing minutes: `wf cache save pnpm` checks the store's size against the entry cap (a tree over four times the cap cannot pack under it) and writes a one-word probe object before packing, so a full tenancy (`StorageQuotaExceeded`) is a `store not packed` reason in seconds, not a refused upload after the pack. Every shim layer asks the store for a sample of what it wrote when it stops (`seeded_checked`, `seeded_present`).

## Platform tiers: the platform is in no key by default

A task passed on x86_64 counts for arm64: no cargo task hashes the platform unless its crate is in the platform tier, and the tier is per crate.

- **Default**: the key is the crate's sources, its dependencies' sources, its lockfile slice and the Rust toolchain. A pass on any platform replays on every other.
- **Platform tier**: every cargo task of the crate (clippy, unit, flow, integration, e2e, contract) adds the named input `platform` (`node -p "process.platform+'-'+process.arch"`, `nx.json`), so each CPU keeps its own entries. A crate is in the tier when its `Cargo.toml` says `[package.metadata.flow] platform = true`, or, with no flag, when `tooling/nx/rust.ts` finds `cfg!(..)`, `#[cfg(..)]`, `#![cfg(..)]` or `cfg_attr(..)` on `target_arch`, `target_pointer_width` or `target_endian` in its `src/`, `tests/`, `benches/` or `build.rs` (comments and string literals ignored; `target_os`, `unix` and `target_family` do not count: every machine that writes the cache is Linux).
- `platform = false` overrides a scan hit that is no CPU difference; give the reason in a comment beside it.
- **No inheritance**: a dependent of a platform crate stays in the default tier; its tier comes only from its own flag or its own code.

## Historical GitHub Actions Nx archives (21 Nov)

The following notes describe the retired hosted Nx archive configuration.

- Layout: the key and the first restore key carry `<workflow>`, the caller's `github.workflow` reduced to `[A-Za-z0-9_-]` (48 characters at most) by the `Name the lineage` step of `.github/actions/nx-cache`. The second restore key is the old unscoped prefix, so the first run of a workflow (and the first run after this change, whose predecessors have no workflow part) still restores the newest entry of any workflow for that stage and shard. Save rules, the 3 GB cap and the entry-count rule are unchanged. Proved by `given_the_nx_cache_action_when_its_keys_are_read_...` (`clis/pipeline/tests/flow/pipeline.rs`); what only a hosted run proves is the restore of the own lineage.
- Premise (measured on `tasks`, 18 to 21 Nov, 4,822 misses): `cli_core`, `mobile_core` and `backend_core` call `pipeline.yml` with the same stage and shard count, so all three wrote `nx-core-tests-<i>of3-Linux-X64-<run>-<attempt>` and a restore took whichever saved last: 136, 130 and 141 of 180 consecutive saves came from another workflow than the one before, and in a 72-job log sample 22 restores came from a sibling and 21 from the same workflow. The explainer called 98 of 332 core misses `expired` (an entry the lineage lost). Integration and cli-e2e have one caller each (1 switch in 51 saves), so they gain nothing.
- Predicted gain: the 1,000 same-shard re-runs (21% of misses) are the pool this can reach; counting only the share lost to sibling restores (about half of the sampled restores) it is about 10 to 20 points of replay ratio on `flow-tests` (now 26%) and `typecheck-lint-unit-tests` (now 32%), none on `integration-tests` and `cli-e2e-tests`. The ceiling for these two stages if every earlier-stored hash replayed is 59% and 62%.
- Measure: `ci.nx.replay_ratio` per stage (`flow-tests`, `typecheck-lint-unit-tests`; `integration-tests` and `cli-e2e-tests` must stay at 18% and 16%), for runs from the first hosted push after this change against the same series of 18 to 21 Nov, via `wf ci db query "<sql>"` over `metrics` (and `tasks` outcome per task). The first run per workflow restores unscoped (warm, but sibling-shadowed), so compare from the second push of each workflow on.
- Cost: none in download (one entry per shard, as now). Quota: each workflow keeps its own lineage, so up to three entries per stage and shard (12 to 39 MB for core, about 100 MB per integration shard if a second caller ever uses it) rather than one newest lineage; for core that is at most 3 x 3 shards x 39 MB, about 350 MB, of the 10 GB.
- Revert rule: if `ci.nx.replay_ratio` for `flow-tests` and `typecheck-lint-unit-tests` is not at least 5 points above the 18 to 21 Nov level over 20 hosted core runs, or the cache quota evicts nx entries (a `miss` line in the `nx` summary after a push), remove `<workflow>-` from the three lines of `.github/actions/nx-cache/action.yml` and the lineage step.
- Not done, by the numbers: a sticky task-to-shard assignment. Every machine of a stage computes the deal from the plan and the weights alone, so stickiness needs the previous push's assignment as shared state; tasks that moved shard are 31% of core appearances but only 89 + 28 of the 4,822 misses (about 3%) had a different shard as the earlier store, since most moved tasks have a new hash anyway. Restoring sibling shards' entries (+3 to +6 points) costs about 80 MB (2 s) per core shard and 400 MB (7 s) per integration shard and would overwrite the shared `databases` directory from another archive; it needs a separate key family and is the next step if the replay ratio stays under the ceiling. The larger gain (a durable per-task remote cache, +25 to +30 points) and the 60% of misses with a new hash (cargo-flow, clippy, unit inputs) are not touched here.

## Every restore and save is a row

- **A restore or save is a row of `cache_events`** (`wf cache event <layer> <restore|save>`): run, attempt, workflow, job, stage, shard, layer (`sccache`, `pnpm`, `metro`, `playwright`, `references`, `other`), phase, key requested, key matched, match kind (`exact`, `restore-key`, `none`), size, duration, outcome (`ok`, `miss`, `timeout`, `error`, `skipped`) and reason. The `cache-summary` action writes it right after `actions/cache`, and the report job merges it like every other table.
- **A failed restore is loud, never red.** The `actions/cache` step is `continue-on-error`, so the job goes on cold, but the event is `::error title=cache restore failed::layer=<layer> key=<key> reason=<text>` (a failed save: `title=cache save failed`), a red line in the step summary, a `warn` event in the log and the gauge `ci.cache.problems{layer,reason}`.
- **The check counts it.** `wf ci cache-health` reads the `cache.event` lines: a failed or timed-out restore is a `degraded` finding (the report job goes red), a failed save a `rejected-write`. The commit comment lists each under `### Cache problems`.
- **Why a target ran is a fact of the plan**, not of the cache: `plan_targets` holds its reason. The older `tasks.miss_reason`, `cache_stage`, `restored_key`, `dir_has_hash` and `db_has_hash` belong to the time when each job restored an archive of its own; nothing writes them since 30 Dec.

## Package task configuration

`wf check --task-config` audits the resolved Nx project graph without running tasks. This includes targets inherited from `nx.json` and generated by the Cargo plugin. Every applicable project needs lint or Cargo clippy. A project exempt from lint has a reason in `clis/pipeline/data/task-config-exceptions.json`. The check reports missing inputs and invalid output and task dependency declarations with the owning project and target.

The staged gate audits when metadata changes. Ordinary source edits keep using their affected Nx targets and configured cache driver. Hosted mobile core runs the full audit once on its first scheduled shard.

</details>
