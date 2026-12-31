---
title: "Code architecture rules: ports and adapters per package type, feature slices and the wf crate split"
date: 2026-11-08
category: architecture
module: repo-layout
problem_type: architecture_pattern
component: development_workflow
severity: medium
applies_when:
  - "Adding or moving a feature, a Rust service or a wf crate"
tags: [architecture, hexagonal, wf]
---

# Code architecture rules

Moved verbatim from the always-on `CLAUDE.md` section "Code architecture" (8 Nov 2026), where a short rule now points here.

Ports and adapters, one shape per package type: dependencies point inward to a pure core (`domain/` does no I/O), the core owns its ports, adapters implement them, one composition root wires them. The layer names of 17 Dec 2026 (`domain/`, `application/` with `application/ports/`, `api/`, `infrastructure/`, `di/`, `testing/`), the roles each layer holds and the target tree of every package type: [`clean-architecture.md`](clean-architecture.md). What holds today and the checks: `docs/solutions/architecture/hexagonal-architecture-by-package-type.md`. A feature owns its slice in `frontend/mla-tamagui/features/<name>` (in-app Nx project, or workspace package with doubles in its `testing` entry; no `-mocks`/`-impl` siblings), imported only through its barrel, `routes/*` or `testing`; an `app/` route file under a feature prefix is a one-line re-export of its `routes/*` module (layouts and shell screens aside). Rust services are `core`/`rs` crate pairs. `clis/wf` is split by concept into crates (`wf-kit` at the bottom; `pipeline` for `wf test`, `wf check` and `wf ci`; `deploy` for `wf ship` and `wf vm`; `secrets`; `rca` for `wf rca`; `harness-core`, `harness-flow`, `harness-browser`, `harness-android` for the runners and their goldens; `wf-bench`, `knowledge`, `agent-config-sync` for their verbs; `wf` is only the router, the help table, `log` and `build-sha`: the one composition root; a crate owns its ports and ships their doubles behind its `testing` feature; plan `docs/plans/wf-crate-split/plan.md`, the CLI restructure `docs/audits/2026-09-02-token-diet-decision-log.md`). Checks: `pnpm run arch:services` (Rust services), each frontend package's `lint` (dependency-cruiser presets from `frontend/feature-kit`, with a known-violations baseline that only shrinks).

## TypeScript only

Use TypeScript (`.ts`, `.tsx`, `.mts`, or `.cts`) for every new JS-family source file in the repo, including test fixtures, root tooling, and configuration. Generate tool-specific JavaScript outside version control when needed. `wf check --arch` rejects tracked plain JavaScript outside the exact-path and content migration baseline in `clis/pipeline/data/package-javascript-known.json`. Remove entries as their files are migrated. Agent config sync copies Claude skill runtime assets locally when needed.

- **Stubs of a real module satisfy its type.** A harness double for `expo-router`, reanimated or skia is written `satisfies` the real module's exported shape (or the harness's own port where the real shape is too large). A stub that drifts from the library fails typecheck instead of failing a test later.
- **Shared test state is a typed port, not a global.** The harness's router and drawer state (`__flowRouter`, `__flowDrawerNavigation`) are reached through one typed module, never `globalThis`.
- **Scripts are TypeScript run by the repo's own tooling** (esbuild or bun, whichever the package already uses), and a build script's output is generated, not committed.
- **Domain data is zod-validated TypeScript**, including test fixtures: a reference solution is a typed record, not a loose `.js` file.
- **A tool that refuses a TypeScript config gets it generated before use:** the source stays `.ts` (typed against the tool's own config type), a `wf` step evaluates it and writes the form the tool reads (for example `.dependency-cruiser.ts` to JSON for `depcruise --config`), and the generated file is never committed. Tools that load TypeScript themselves (Metro since Expo SDK 57, Babel since 7.28, `app.config.ts`) use it directly.

## Complexity

A TypeScript function has at most 20 ways through it. The linter's `complexity` rule counts each `if`, `?:`, loop, `&&`, `||`, `??`, `?.` and default value; a `switch` is one, whatever its cases. Nested functions count for themselves. Tests are left out, and so is plain JavaScript, which must become TypeScript once it is edited. There is no exception list and no inline exception: split the function.

What worked when the first 112 functions were split: a component's sections become components, its state and handlers a hook; a chain of `if`s over a kind becomes a table from kind to function; the calculation behind a screen becomes one pure function in `domain/`. A condition inside a dependency array counts too.

TypeScript has no second limit for cognitive complexity: of the 13 functions above 25, 12 also have more than 15 ways through them, so lowering this limit to 15 finds them.

A Rust function has at most 30 ways through it, counted the same way by `wf check --complexity`: each `if`, loop, `&&`, `||`, match guard and `let … else`; a `match` is one, `?` and what a macro expands to are none. Tests are left out. Clippy's own rule is not used, because it counts the branches inside logging and assertion macros. The limit is to come down later; the report's `over20` says how many functions stand in the way.

## Typed Python and clean architecture

Annotate Python function parameters and return types. `wf fuzzer check-code` runs Ruff and ty on new Python files and on the Python fuzzer. It also type-checks the TypeScript analyzer. The Python migration baseline records existing fuzzer diagnostics by source, rule, and count and names older standalone Python files awaiting adoption. Remove entries as each file is typed.

Python packages use `domain/`, `application/`, and `infrastructure/` today, and add `api/`, `di/` and `testing/` with the layer migration ([`clean-architecture.md`](clean-architecture.md)). Domain code is pure. Application workflows own their ports. Infrastructure implements them. Keep package-level files for initialization and composition and keep fixtures under `tests/` or `testing/`. The check discovers package roots from tracked `__init__.py` files and checks their layout, direction of imports, and domain I/O imports. Local pre-commit and hosted core checks use the same command.
