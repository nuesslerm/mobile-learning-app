---
title: Build cache layers and stores
---

# Build cache layers and stores

A target runs when no earlier pass has the same input hash; its result and declared outputs are kept in a shared store. A compile that does run takes each unchanged crate from the compiler cache. Downloads (packages, browsers, reference clones) come from the CI host's own archive cache.

| Layer | Holds | Where | Key | Kept |
|---|---|---|---|---|
| `targets` | verdicts and declared outputs of targets | shared store, `nx/` | input hash of the target | 14 days |
| `compiler` | Rust compile output | shared store, `sccache/` | source, flags, compiler, dependencies | 7 days |
| `packages` | the package store and the Cargo registry downloads | archive cache of the CI host | lockfiles | until evicted |
| `browsers` | Playwright's browser and its system packages | archive cache of the CI host | Playwright version, runner image, architecture | until evicted |
| `references` | git objects of the shallow parity clones | archive cache of the CI host | the pinned commits | until evicted |

`clis/blob-cache/data/budget.json` names the prefix, lifetime and caps of each layer in the shared store. The layer names never change with a tool; the prefixes are the ones the stores' lifecycle rules were made with. `probe/` (one day) holds the write test of `wf ci preflight`, and `meta/` the generation pointer, which never expires.

## Who starts it

`wf run`, `wf ci run` and `wf check --staged` start two loopback servers, one for the build engine and one for the compiler, and stop them at the end. Nothing else needs a wrapper. `wf cache compiler -- <command>` does the same for a command that is not a target. `wf cache --help` documents the store list, the counters and the metrics.

- **Which store.** `~/.config/wf/cache.json` chooses `local` or `blob` for each layer: `{"targets":"blob","compiler":"blob"}`. Both default to `blob`, the store list of the vault, today Cloudflare R2. CI writes the same file (`.github/actions/configure-cache`). With several stores, each key has a fixed order of them, weighted by price (`clis/blob-cache/data/store-prices.json`).
- **Who writes.** Only a clean tree on `origin/dev` with the pinned tools. Everything else reads.
- **When a store is down.** A required store that cannot be used fails planning, because a run that ignored it would run everything. A spending stop, the kill switch `WF_BLOB_CACHE=off` and `"enabled": false` in the budget are decisions, not faults: the run says `build cache disabled for this run, <why>` and every layer runs cold.
- **Setup.** A checksum-pinned `wf` (`.github/actions/install-wf`) builds this commit's `wf` through the same cache, and every later job downloads that one.
- **Invalidation** is by key, never by hand. `wf cache purge <layer>` starts an empty generation.

## Prove a replay

Run one target twice with fresh `NX_CACHE_DIRECTORY` and `NX_WORKSPACE_DATA_DIRECTORY` folders. The second `cache.session.finished` record of the `targets` layer shows `hits: 1`; a replay from this machine shows `requests: 0`. With an Azure store in the list, run `az login` first.

## Docker builds

The registry keeps complete images under `inputs-<input hash>` and layer caches under `docker.io/<namespace>/<image>:buildcache`. T3 and Orca compile their dependencies in one layer and the service in the next, both with the compiler cache on a disk BuildKit mounts and, in eligible CI builds, a remote store. Compiled output is per architecture.

A Rust service with its own Cargo workspace (reporting-service so far) has its own image hash. Its `.cargo/config.toml` points `target-dir` at `backend/target`, so dependencies are shared between services.

## Rules

- A cached target that writes files lists them in `outputs`; one that only passes or fails lists none. `frontend/libraries/build-graph` (`targets.test.ts`) fails on a cached target that is neither a known verdict nor a declared file writer.
- Vite packages use a single build command that writes a clean package `dist`. The build graph infers its output and hashes the effective Vite environment. Hosted dashboard and browser harness builds replay it from the shared store. Live dashboard data is added after the bundle is built.
- The web and EAS exports are the cached targets `export:web` and `export:eas`. Their keys contain the source and build environment, including Expo dotenv files. `publish:eas` uploads the prepared output with `eas update --skip-bundler`. Browser shards consume the one stamped export uploaded by the web-export job.
- A Rust task (`tooling/build-engine/rust.ts`) is keyed by its crate (`rust`), its path dependencies (`^rustProduction`), its workspace's `Cargo.toml` and `.cargo/config.toml`, and its slice of `Cargo.lock`: `tooling/build-engine/cargo-lock-slice.ts`, a runtime input, hashes only the lock entries the crate's dependency closure reaches (as `wf ship` keys images), so a lockfile edit for one crate reruns the crates that build it, and a comment reruns nothing. A lockfile that does not parse, or lacks the crate, is hashed whole.
- Every crate is a project of its own (`crate-<name>`), also one inside a pnpm package. A package script may not test or check a crate. A crate's `cargo-flow` runs every file in its `tests` folder except `integration.rs`, `e2e.rs` and `deployed_verification.rs`, so no test file is left out; `[package.metadata.flow] features` names the cargo features they need.
- What a crate's tests read beyond the crate is in its `[package.metadata.flow]`, all from the crate dir: `inputs` (files, for the flow tests), and `uses` (crates whose binaries the flow and integration tests build and run, from any workspace: their sources, path dependencies, workspace files and lockfile slice, for those tasks only, not clippy or unit). A `uses` name that is no crate stops the graph with an error naming it on stderr; `wf run` gives Nx `NX_ISOLATE_PLUGINS=false`, as a plugin worker's stderr can be lost when Nx exits. Never override a crate's `cargo-flow` inputs in a `project.json`: that replaces the plugin's list, lockfile slice and `externalDependencies: []` with the whole lockfile.
- A declared glob (`inputs`, a `uses` crate's dir, e2e group files) leaves out every crate nested under it, which is a project of its own; Nx applies a task's `!` file sets to all of them, so a nested crate the task itself names stays in.
- A split Rust flow suite declares private test modules from `tests/flow_units/<layer>/` in `tests/flow.rs`. The graph generates one `cargo-flow-<module>` target per module, with the crate’s sources and dependencies, its owning test file, `tests/flow/support/`, workspace inputs and declared external inputs. CI consumes the generated targets. A split suite has no aggregate target. The graph rejects missing module declarations, overlapping test filters and tests outside the owning modules.
- A crate with a `tests/integration.rs` has a `cargo-integration` task next to `cargo-flow`, keyed like it plus `[package.metadata.integration]` (`inputs`, `uses`; `evidence`, a coverage app name (`orca`, `t3`): the chain is planned on every push, not only when reached, because its trace bundle refreshes `docs/plans/rca-parity/coverage/<app>-evidence.json`).
- `frontend/libraries/build-graph` answers "which targets read this file" from one load of the graph, for the repository and for a small sample workspace (`src/testing/fixtures/sample.ts`) under the real `nx.json` and plugins. Add a case there when a target gains or loses an input: no copy of the repository, nothing runs.
- A slow part of an integration suite is its own target: `[package.metadata.integration.groups]` lists `<group> = { filter = "<libtest filter>", files = [...] }`. `cargo-integration-<group>` runs the filter and is keyed by the crate plus its `files`; `cargo-integration` skips every filter. `crate-t3-serve` has the recorded replay sets, and `every_recorded_set_on_disk_has_a_test_above_and_so_a_task_of_its_own` fails when a new set is missing.
- A candidate crate replays its recorded sets by feature: `[package.metadata.integration.replay] sets = [...]` on the candidate (orca-serve, t3-serve) and `rows = [...]` on each mapping crate. Each feature is the target `replay-<crate>` (or `replay-<crate>-<feature>`), keyed by the candidate's wiring, its cassettes and the mapping crate's own dependencies. The test file has one `feature_test!` entry per feature.
- An integration target keeps its run records in its outputs: it runs with `WF_TEST_OUTPUT_DIR` set to `.agents/tmp/test-output/<crate>/<target>/`, removed first, so a replay still has a report and a trace to publish. The record is that of the run that made the entry.

## Platform tiers: the platform is in no key by default

A task passed on x86_64 counts for arm64: no cargo task hashes the platform unless its crate is in the platform tier, and the tier is per crate.

- **Default**: the key is the crate's sources, its dependencies' sources, its lockfile slice and the Rust toolchain. A pass on any platform replays on every other.
- **Platform tier**: every cargo task of the crate (clippy, unit, flow, integration, e2e, contract) adds the named input `platform` (`node -p "process.platform+'-'+process.arch"`, `nx.json`), so each CPU keeps its own entries. A crate is in the tier when its `Cargo.toml` says `[package.metadata.flow] platform = true`, or, with no flag, when `tooling/build-engine/rust.ts` finds `cfg!(..)`, `#[cfg(..)]`, `#![cfg(..)]` or `cfg_attr(..)` on `target_arch`, `target_pointer_width` or `target_endian` in its `src/`, `tests/`, `benches/` or `build.rs` (comments and string literals ignored; `target_os`, `unix` and `target_family` do not count: every machine that writes the cache is Linux).
- `platform = false` overrides a scan hit that is no CPU difference; give the reason in a comment beside it.
- **No inheritance**: a dependent of a platform crate stays in the default tier; its tier comes only from its own flag or its own code.

## What each layer says about itself

- **One record per layer and session.** `cache.session.finished` (JSON, in the job log) holds the run, job, outcome, duration and counters. For the `compiler` layer, `compiler` counts what the compiler asked for and `store` what reached the store. The dashboard shows them as `targets`, `compiler` and `compiler store`.
- **One row per restore or save of an archive.** `wf cache event <layer> <restore|save>` writes to `cache_events`: key requested, key matched, size, duration, outcome and reason. The `cache-summary` action calls it.
- **A failed restore is loud, never red.** The job goes on cold; the log has `::error title=cache restore failed::…`, and the gauge `ci.cache.problems` counts it.
- **`wf ci cache-health`** is the last step of the report job. It exits 1 on a degraded layer, a refused or dropped write, or an entry the store acknowledged but does not hold. A disabled cache is a note. The commit comment shows the same verdict. Alerts: `docs/runbooks/cache-health-alerts.md`.
- **`wf ci cost`** reports what the stores were billed and what CI measured, apart from each other.
- **Why a target ran** is a fact of the plan: `plan_targets` in the CI database and the CI tab of the dashboard.

## What planning refuses

`wf ci plan jobs`, `wf run` and the commit hook read the graph and refuse it when a check or test leaves out what it is or reads, when a package with tests has no lint, or when a lint reads no file of its own package (`clis/wf-run/src/domain/declared.rs`). There is no list of exceptions.

## Measured

- Setup and layers, 14 Nov: `docs/benchmarks/reports/2026-11-14-ci-cache-bench/`. The compiler cache saved 96 s per use for 268 MB; a restored Rust target directory saved less for more, so it is not cached.
- No job can skip the package install: every target runs through the build engine, which is a package (15 Nov).
- The CI host shares 10 GB between all archives and evicts the least recently used. An archive saved on `dev` is not visible on `main`.
