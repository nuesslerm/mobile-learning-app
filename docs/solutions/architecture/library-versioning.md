---
title: "Library versioning: every library has a stable, monotonic version, enforced by wf check --library-versions"
date: 2026-12-09
category: architecture
module: libraries
problem_type: architecture_pattern
component: development_workflow
severity: medium
applies_when:
  - "A crate or package other code consumes is added, moved, released or bumped"
  - "A consumer takes a library by path, or a manifest version moves without a release"
symptoms:
  - "A crate that 142 of 145 allowed workspace crossings point at has no registry entry and no release"
  - "A TypeScript library is 0.0.0, 0.0.1 or 1.0.0 with no rule behind the number"
  - "A release number was skipped (mimic-script-host went 0.1.8 to 0.1.10)"
related_components:
  - libraries.json
  - registry/index
  - clis/pipeline/data/library-versions-known.json
  - docs/plans/versioned-libraries/plan.md
  - docs/solutions/workflow/scheduled-task-clocks.md
tags: [libraries, versioning, semver, registry, wf-check, issue-127]
---

# Library versioning

Issue #127 section A-DBS found 9 registered Rust libraries consistent (manifest equals the latest release in `registry/index`) and the rest not: the `agent-api-*` and `exec-*` crates under `libraries/agent-api/`, which almost every allowed workspace crossing points into, are `0.1.0`, unregistered and unreleased, and the 22 frontend libraries carry three different versions. This page is the rule; `wf check --library-versions` is its enforcement; `wf lib outdated` and the weekly clock keep it current.

## What is a library

- **Rust:** a crate that another workspace consumes: every crate under `libraries/`, every crate in `libraries.json`, and every crate another workspace takes by path (a `wf check --workspace-crossings` target). A crate under `libraries/` with `publish = false` is exempt unless something takes it by path.
- **TypeScript:** a package in `frontend/libraries/*`, `frontend/feature-kit` or `dbs/*/ts`.

An app, a service or a CLI is not a library and has no rule here.

## Rules

1. **Semver.** A breaking change is a major bump. Below 1.0 a library is only `0.MINOR.PATCH`, and a breaking change is a minor bump.
2. **Monotonic, never reused.** A release is the next patch, the next minor at patch 0, or the next major at `.0.0`; a skipped number stays skipped (the index lists what was released, in order) and a number is never published twice.
3. **Rust is registered.** A Rust library has an entry in `libraries.json` and is released to the `mla` registry (`wf lib release <name> <bump>`). A release is the only thing that changes its manifest version, so the manifest version always equals the latest in `registry/index`.
4. **Rust is consumed by version.** A consumer writes `name = { version = "0.1", registry = "mla" }`, never a path (budget `versioned-library-path-deps`). Only a library's own manifest names a sibling by path, beside its version and registry.
5. **TypeScript is private-internal.** A TypeScript library is consumed only inside the pnpm workspace, so it is `"private": true` at version `0.0.0` (the number carries no meaning, a deploy is the app's EAS Update), and siblings are `workspace:*`. A TypeScript library that is published instead drops `private`, sets a `publishConfig` and a real semver, and follows rules 1 and 2.

## Enforcement

`wf check --library-versions` prints one JSON report (libraries counted, findings, which are known) and exits 1 on a violation. Findings, by key prefix:

| Key | Meaning |
| --- | --- |
| `rust-unregistered` | a library with no `libraries.json` entry |
| `rust-unpublished` | registered, but `registry/index` has no release |
| `rust-version-mismatch` | manifest version is not the latest release |
| `rust-version-skipped`, `rust-version-order` | the index skips a number, or lists one at or below the one before |
| `rust-path-dep` | a path dependency on a registered library (the same scan as `versioned-library-path-deps`) |
| `ts-no-version`, `ts-version` | no version, not x.y.z, or private but not `0.0.0` |
| `ts-public-no-publishconfig` | neither private nor published |
| `ts-workspace-dep` | a sibling taken by anything but `workspace:*`, or a `file:`/`link:` dependency |

The violations that exist today are recorded in `clis/pipeline/data/library-versions-known.json` and the list only shrinks: a finding that is not in it fails, an entry that no longer occurs fails (remove it), an entry without a reason fails, and an entry added since HEAD fails. `--write-known` rewrites it from the current findings, keeping reasons; use it only to remove entries. The check runs in lefthook pre-commit (job `library-versions`, on a change to a manifest, `libraries.json`, `registry/**` or the list), in `architecture.yml` beside the layout check, and as the gated budget `library-version-violations` (limit 0).

## Periodic update checks

`wf lib outdated --json` reports per library the manifest version, the latest release, the consumers whose `Cargo.lock` pins or whose manifest requires something older, and says outright that third-party dependencies are not checked (a crates.io lookup per crate is not cheap; run `cargo outdated` in a library's workspace). The weekly `Library update check clock (weekly)` fires a tick into the persistent `schedules` session, whose standing steps are `docs/runbooks/library-update-check.md`. There is no scheduled workflow for it: the tick needs judgement (which consumer adopts which release), and a workflow would only print what the verb prints.

## Shrinking the list

Register and release the `agent-api-*` and `exec-*` crates (or fold a crate into its only consumer's workspace), the TypeScript libraries are already private at `0.0.0` (issue #127 D6), so only the Rust entries remain. The `mimic-script-host` gap is permanent: the entry goes when the crate is retired.

## Hook launcher

A git hook runs the checkout's own build: `${CARGO_TARGET_DIR:-clis/target}/debug/wf-lazy`. The `wf` on PATH is a release build that goes stale, and a hook that calls it checks the tree against old rules (the `secrets` job did, until it was moved to `wf-lazy`). `wf check --hook-launcher` fails on a `wf` command word or `command -v wf` in a `lefthook.yml` job or an `.lefthook/**/*.sh` script. A deliberate use is recorded with its reason in `clis/pipeline/data/hook-launcher-known.json`, which only shrinks (same rules as the library list); today that is the `rust-clis` job, which runs every flow suite a second time against the installed full `wf` as the parity oracle for the thin binaries. It runs in lefthook (job `hook-launcher`), in `architecture.yml` and as the gated budget `hook-launcher-violations` (limit 0).
