---
title: Hexagonal architecture by package type — one dependency rule, a shape per package type, and the checks that hold it
date: 2026-10-21
updated: 2026-12-02
category: architecture
module: repo-root
problem_type: architecture_pattern
component: development_workflow
severity: medium
tags: [architecture, hexagonal, ports-and-adapters, composition-root, dependency-overrides, dependency-cruiser, ast-grep, ls-lint, package-types]
applies_when:
  - "adding a module, port, adapter or test double to any package"
  - "adding a package or a feature, or choosing its shape"
  - "adding or changing an architecture check"
related_components: [frontend, service_layer, tooling, testing_framework]
---

# Hexagonal architecture by package type

This is the repo's one architecture doc: the dependency rule, the shape of each package type, what holds today and how it is checked (with the command), the target, and which test covers which ring. The work that moves every package from today to the target is issue 117 (sections E to I); the older plan `docs/plans/hexagonal-architecture/spec.md` numbers 16 package kinds, which this doc no longer does. An owner decision recorded in that issue or plan can change a target here. Where an older doc or plan disagrees with this one, this one wins.

## The dependency rule

Every dependency points inward.
- **The core does no I/O.** The core is the domain plus the application. It touches no file, network, process or environment, and (target) no wall clock or randomness: those come in as arguments or ports. Logging through `Logger.*` (TypeScript) or `tracing` (Rust) is the one allowed ambient effect.
- **The core declares a port for each outside capability it needs**, named in its own words (`SessionStore`, `MetricsStore`, `LeetCodeGatewayPort`), never after the technology.
- **A driven adapter implements one port over one technology.** A driving adapter (router, CLI handler, screen, route module, Lua binder) turns input into a use-case call.
- **The composition root is the only module that names a concrete adapter.** It reads configuration once, builds the adapters and hands them in. It builds the graph; the entry point runs it (leetcode: `di/LeetCodeContainer.tsx` builds, `routes/_layout.tsx` mounts).
- **The package that owns a port ships its double**, in its own testing module. There are no `-mocks` or `-impl` sibling packages.
- **A package has only the rings it needs.** A package with no I/O has no ports; a package that is all I/O has no core.
- **Every package is a ring package, and every ring package has a `testing` ring.** No Rust crate or TypeScript library is a flat bag of files: even a one-ring package names its ring (`domain/`, `application/`, `infrastructure/`). `testing/` holds the package's doubles, fixtures and golden files, exists as soon as the package has one, and is imported by no production ring. Decision, owner, 2 Dec 2026; the move from today is issue 117, sections E and H.
- **No DI framework.** A TypeScript port is a type and its adapter a factory function (`createLiveLeetCodeGateway(baseUrl)`), not a class. A Rust port is a trait. Wiring is plain code.

## Vocabulary

- **Ring**: one layer, from the inside out: domain, application, adapters, composition root. **Port**, **adapter** and **composition root** are as in the rule above; a **double** is a fake implementation of a port.
- **Transport seam**: a narrower trait an adapter defines for its own tests (watchdog's `DockerCommand` under its Docker adapter). The application never names it.
- **Ratchet**: named files exempt from a rule while they migrate (ast-grep `ignores`, a dependency-cruiser known-violations baseline). It only shrinks; a glob is never a ratchet entry.

Every package is a ring package of one of eight types (`clis/pipeline/data/package-types.json`), except config. A type is one hexagon with a fixed ring set, and a package lists the rings it has: "only the rings it needs" decides which. A type is named for what the package is; the role inside it (a shared adapter, a contract crate, a capability group) is the ring subset, listed in the Members column below.

Where the rings live in a Rust service, a CLI, a feature and a small tool:

| Ring | Rust service (`rust-service`) | Hexagonal CLI (`rust-cli`) | Feature (`ts-feature`) | Small tool (`ts-tool`) |
| --- | --- | --- | --- | --- |
| domain | `core/src/domain/` | the pure modules of a `wf-*` crate (planning, parsing, rendering) | `domain/` | `src/core/` |
| application | `core/src/application/` | the crate's command handlers, `fn(&[String]) -> Option<i32>` | `state/` (hooks, stores) | `src/core/` |
| ports | `core/src/application/ports.rs` | in the crate that owns them (`Device` and `Platform` in `harness-core`, `Backend` in `secrets`) | `domain/ports.ts` | parameter types in `src/core/` |
| driven adapters | `rs/src/infrastructure/` | the I/O modules of each crate, over `cli-http`, `cdp`, `wf-tailnet` | `data/` | `src/adapters/` |
| driving adapters | `rs/src/api/` | `wf-kit`'s one dispatcher over each crate's `COMMANDS` | `ui/`, `routes/` | entry files, `src/ui/` |
| composition root | `rs/src/main.rs` | `clis/wf` (`main.rs`, `routes.rs`: every crate's commands and help); a thin `src/bin/wf-<name>.rs` per crate for its tests | `di/` | entry files at `src/` |
| doubles | `core/src/testing.rs` (feature `testing`) | feature `testing` of the crate that owns the port (`wf-tailnet`, `harness-browser`); `wf-testkit` for the shared ones | `testing/` | `src/testing/` |

Ports sit in `application/` where an adapter may import the application ring (Rust services). In a feature, `state/` holds React hooks and stores that an adapter must not import, so ports sit in `domain/ports.ts`. Same sentence either way: the core declares the port in the innermost ring the adapters may import.

## Showing a structure before you build or move

New feature work and refactor work that adds, moves or renames folders is shown to the user as the final folder structure before the first file moves, in the plan, the issue or the PR description, and again whenever the plan changes. Moving files first and explaining after costs a back and forth; the sample is what the user reviews. A single file or a folder inside an existing ring needs one line naming the folder, not a tree.

- One tree from `frontend/` (or the repo root for another package type), the final state and not a diff. The header line says what it is: `(proposed; one slice after D)`.
- Mark each folder `(unchanged)`, `(new)` or `(moved from <old path>)`, and give it one annotation: what it holds, or what its ring is. Files go on the same line separated by `·`, groups as `{a,b}`.
- Every package the work touches is in the tree, libraries included, each with its own shape; a feature shows its rings (`domain/ data/ state/ ui/ di/ routes/ testing/`).
- Where a choice is open (a folder inside a feature or a library), show the recommended tree and say in one line what the other choice would change.
- Show the tree before building, not after. Once the user has agreed to a placement, put a `Decision` in the issue so it is not asked again.

Example (issue 86, section D close-out; the editor folded into the leetcode feature, as landed):

```
frontend/                                              (landed 21 Nov; was proposed one slice after D)
├─ libraries/
│  ├─ webview-rpc/            the bridge (unchanged)
│  │  └─ src/ ports/transport · core/{client,server,protocol} · adapters/{webviewHost,webviewPage} · testing/{loopback,emulatedWebView}
│  ├─ code-editor-api/        the typed editor API (D adds tree, syntax, complete)
│  │  └─ src/ ports/{protocol,host,engine} · core/{engine,treeJob,validate,plan,client,mirror,changes,revisionLog}
│  │          core/syntax/{tree,classify,blocks}  pure questions over a tree reply
│  │          adapters/{rpcEngine,rpcServer} · testing/{contract,treeContract,stringHost = fake editor,treeParsers,faults}
│  └─ flow-test-harness/      session.editor(): API calls + mirror, now config() and press()
└─ mla-tamagui/features/leetcode/     ONE feature, hexagonal rings; code-editor/ is folded in
   ├─ domain/                 pure, imports no I/O
   │  ├─ ports.ts · models · judge · toolbar · completionEntries
   │  ├─ run/                 the runner capability: execution · verdict · runParams · caseDisplay
   │  └─ editor/              editing · languageProfile · voiceEditPlan · editMark · errorJump · configPatch · documentWrite (planWrite/writeThrough) · editorForwarding (messages → API) · types
   ├─ data/                   adapters
   │  ├─ editor/cm6/          cm6Host · completion* · languageExtensions · syntaxTreeRead · page source → bundle (generated) · editorHtml · webViewEditorBridge
   │  └─ pyodide/             on-device runner (unchanged)
   ├─ state/                  stores · ports.tsx · autocompleteSettingStore
   │  └─ editor/              editorSettings · palettes
   ├─ ui/
   │  ├─ editor/              EditorInput (React) · toolbarKeys · helperbars/{Syntax,Action}Toolbar · EditorHelperRails
   │  ├─ run/                 RunOutcomeCard · RunCaseList (the runner's view)
   │  └─ …                    screens, unchanged
   ├─ di/                     LeetCodeContainer, the one composition root
   ├─ routes/ · plan/         unchanged
   └─ testing/                fakePageHost · fake CodeRunner
```

## Package types

The definition of each type (what decides membership) and the closed list of roles each ring may hold (value object, handler, controller, adapter, module, ...): [`package-types-and-roles.md`](package-types-and-roles.md) (proposed 17 Dec 2026).

Ten types. A package has any subset of its type's rings, always with `testing/` when it has a double or fixture (see the dependency rule).

| Type | Rings, inside to out | Edges inside a package | Members |
| --- | --- | --- | --- |
| `rust-service` | `domain`, `application`, `infrastructure`, `api`, `bin`, `testing` | `application -> domain`; `infrastructure -> application, domain`; `api -> application, domain` (never `infrastructure`); `bin -> all`; `testing -> domain, application` | a backend as a pair of crates: the core crate (`domain`, `application`, `testing`) and the binary crate (`api`, `infrastructure`, `bin`, `testing`): leetcode-backend, leetcode-auth-cookie-capture, reporting-service, remote-chat-agent, watchdog, vm-ops-api |
| `rust-cli` | `domain`, `infrastructure`, `bin`, `testing` | `infrastructure -> domain`; `bin -> all`; `testing -> domain` | the 44 `clis/*` crates, rca-exec, agent-config-sync, the vnc-auth-capture listener |
| `rust-lib` | `domain`, `application`, `infrastructure`, `testing`, any subset | as `rust-service` for the rings it has | shared crates, by the rings they carry: `rca-core` (`domain application`); the 13 `rca-group-*` capability groups (`application`); shared adapters `host`, `opencode`, `speech`, cdp, cli-http, telemetry, wf-kit, service-kit, agent-api-client (`infrastructure`, plus `domain` for a pure part); the `agent-api-*` and `exec-*` contract crates (`domain`, the shared kernel); `exec-testkit`, `wf-testkit` (`testing` only, shared by many crates, so not folded into one crate's `testing/`) |
| `db-package` | Rust: `domain`, `application`, `infrastructure`, `testing`; `ts/` side: `schema`, `testing` (the type `db-ts`) | as `rust-lib`; `infrastructure -> application -> domain`; `ts/src/schema` has no import but `zod` | `dbs/perf-store`, `dbs/ci-store`: one home of a database's SeaORM entities, migrations, ts-rs bindings and Zod schemas (see the section below) |
| `ts-feature` | `domain`, `data`, `state`, `ui`, `di`, `routes`, `testing` | `data -> domain`; `state -> domain`; `ui -> domain, state`; `di -> domain, data, state`; `routes -> di, ui`; `testing -> all` | leetcode, tamil-writing, coding-agent, service-report, dashboards; settings and the shell (`state`, `ui`, `routes`, `testing` only: presentation features) |
| `ts-lib` | `ports`, `core`, `adapters`, `ui`, `testing` | `core -> ports`; `adapters -> core, ports`; `ui -> core, ports`; `testing -> all` | libraries by the rings they carry: `@lib/logging`, `code-editor-api`, `webview-rpc`, `keyboard`, `navigation`, the skins (`ports core adapters`); `app-config`, `app-di`, `gesture-geometry`, `lint-rules`, `voice-edit-dsl`, `@app/remote-chat-agent-contracts` (`core`); `@lib/browser-client` (`adapters`); `@lib/tamagui-design-system` (`core` with theme, primitives and `lib/`; `ui` with ui and composites); `@lib/flow-test-harness` (`adapters`: driver, stubs, vitest wiring) |
| `db-ts` | `schema`, `testing`; the entry `index.ts` at the root | `testing -> schema` | the `ts/` side of a `db-package`: `@db/perf-store`, `@db/ci-store` |
| `ts-tool` | `core`, `adapters`, `ui` (pages only), `testing`; entry files at the root | entry `->` `ui`, `adapters` `->` `core` | `@lib/hook-runtime`, `tooling/browser-harness`, `tooling/mimic-drivers` |
| `ts-app` | `app`, `lib`; the `features/` it composes are their own `ts-feature` packages | `app -> lib` and the features (through their barrel, `routes/*` or `testing`); `lib` imports libraries only; no feature imports the app | `frontend/mla-tamagui`, the one app: `app/` is expo-router routes and the composition root (every route is a one-line re-export of a feature's `routes/*`), `lib/` is the platform shims that wire library ports. No UI lives in the app: the drawer, native chrome, navigation boundary and route logger are `features/shell` (a presentation feature), and the crash handler and run id are `ts-lib` adapters |
| `config` | none | none | declarative files with no decision: Terraform, compose files, Dockerfiles, `vm-apps.json`, `infra/tailscale/policy.hujson`, lint configs, `clis/secrets`, `clis/app-bench`, `frontend/feature-kit` |

Between packages one rule replaces a dependency list per type: a package imports another package's inner rings (`domain`, `application`, `ports`, `core`) and, in tests, its `testing` ring; it never imports another package's `infrastructure`, `api`, `adapters`, `ui` or `bin`. A package with only outer rings (a shared adapter) is therefore reachable only by a package that has a composition root (`bin/`, `di/`, `app/`). A feature imports no other feature; nothing under `features/` imports the app.

Glue (a script that only sequences other programs) is not a package: its decision goes into wf (root rule: capability goes in a `clis/*` package) or into a `ts-tool`. There is no TypeScript service type (empty since vm-ops-api moved to Rust, `docs/plans/vm-ops-api-rs/plan.md`).

The manifest holds 8 types in use today (2 Dec 2026): `rust-service`, `rust-cli`, `rust-lib`, `ts-feature`, `ts-lib` and `config`; issue 117 section E adds `ts-tool` and `ts-app`. The Rust crates were collapsed from ten types by moving the old distinctions into the arch table: `pure = true` (the crate does no I/O), `flat = true` (a pure crate whose domain is the whole crate), `kernel = true` (a contract crate), `io = true` (an adapter crate) and `noConsumerDeps = true`/`devOnly = true`. Mapping: `rust-core` and `rust-rs` became `rust-service`; `rust-single-hexagon` and `cli-crate` became `rust-cli` (the old `adapters` ring is `infrastructure`); `rust-flat-core`, `rust-group`, `rust-contract`, `rust-flat-adapter`, `library` and `rust-testkit` became `rust-lib`; `hexagonal-feature` and `presentation-feature` became `ts-feature`; `hexagonal-library` and `component-library` became `ts-lib`.

Decision on the 13 capability-group crates, 2 Dec 2026: they stay separate `rust-lib` crates carrying only `application/`, not modules of `service-core`. Measured the same day: 13 crates, about 14,100 lines, each depending on `rca-agent-core`, `rca-exec-channel` and its own `agent-api-*` and `exec-*` crates. Merging them would make every group edit rebuild and retest all of them, which the crate-split decision (D1) and the sub-minute pre-commit goal of issue 117 rule out. The same holds for `host`, `opencode` and `speech`. Other choice: merge into `service-core/application/<group>/`; the cost is the rebuild above.

The `e2e/*.lua` files are test cases, not packages; wf's device harness runs them. The per-package assignment, with deletions and folds (the registry-service library, the wf-blackbox tooling package, the dev-tools feature and the leetcode-contracts library), is the plan's inventory.

### Rust service (`rust-service`)

- `core` crate: `domain/` (pure), `application/` (use cases; `ports.rs` holds one trait per driven capability, 22 across the five older cores today, and vm-ops-api's are the table in `docs/plans/vm-ops-api-rs/plan.md`, section 4, "Ports"), `testing.rs` (fakes, feature `testing`). Pure dependencies only. `rs` crate: `infrastructure/` (one module per adapter, config via clap `env`), `api/` (thin axum handlers; `pub fn app(Ports, Settings) -> Router` shared by `main` and the flow tests, `backend/leetcode-backend/service/src/api/mod.rs:60`), `main.rs` (composition root).
- Rule: `api → application → domain`; `infrastructure → application`; `api` names no infrastructure.
- No layer without a need: leetcode-backend has no `domain/`; watchdog has no `api/`. `backend/service-kit` is an adapter library used by `main`, `api` and `infrastructure`, never by a core.
- vm-ops-api (`backend/vm-ops-api/{core,rs}`) has a `domain/`, and its composition root, `main.rs` (removed), also serves `--healthcheck` and the three helper subcommands that its sibling containers run. The generated host scripts (the self-redeploy smoke test and swap, the app redeploy) are render functions in the `scripts/` folder of the core's `application/` ring (a removed directory), held to their snapshots (`core/tests/snapshots/`) by golden tests. It is the only vm-ops-api, with no standby and no fallback (a broken one is fixed or the VM is recreated): `docs/plans/vm-ops-api-rs/plan.md`, sections 4 and 5.
- Today: `pnpm run arch:services` exits 0. Cargo keeps axum, reqwest and the `rs` crate out of `core`. remote-chat-agent's `rs` crate holds `api`, `infrastructure` and `main.rs` only (ls-lint and `rca-service-holds-adapters-only` keep `domain` and `application` from coming back): its use cases, rules and the ports they call out through are `backend/remote-chat-agent/service-core` (the environment is one of them: `Environment`, with `ProcessEnv` as its adapter), the thread engine is `core`, and the executor WebSocket and the request auth are `infrastructure/ws_channel.rs` and `api/auth.rs`. The only api module that names infrastructure is `api/app.rs`, the composition root (the one ignore of `api-does-not-use-infrastructure.yml`).
- Holes today: the layer rules read `crate::x`, `super::x` and `super::super::x` paths and use lists one level in (`use crate::{api, infrastructure::log}`; the util rules `names-infrastructure`, `names-api` and `names-application` in `backend/arch-utils`), and the purity rule (`does-io`) reads `std`/`tokio` `fs net process env signal`, `reqwest`, `axum` and `dirs` the same way for every crate its `files` globs name. `wf check --budget` holds those crates' manifests to the same rule (`backend-core-io-violations`) and the crates against each other (`wf check --layout`, edges pass, from `mayDependOn` in `clis/pipeline/data/package-types.json`: a testkit is reachable through dev-dependencies only, a `library` (an adapter library) names nothing that consumes it, not even as a dev-dependency, and a pure package depends on no `library`; a `rust-group` names only contracts and cores, never another group, an adapter or the rs crate; a `rust-flat-adapter` names no other adapter; `agent-api-*` -> `exec-*` is an allowed contract edge). The `cargo-dep-violations` budget and its hand-written crate lists are gone; `exec-testkit` is no longer limited to five named crates, any typed package whose type has `rust-testkit` in `mayDevDependOn` may dev-depend on it. Only a count catches a core that probes the file system through `Path::exists`, or that calls the system clock or randomness directly (no rule forbids it yet): remote-chat-agent's thread core asks the `Clock` and `IdSource` ports (`backend/remote-chat-agent/core/src/domain/ids.rs`), which the service implements over the system (`rs/src/infrastructure/system.rs`) and the core's tests double (`core/src/testing.rs`, feature `testing`), but `service-core` still makes UUIDs and reads the clock directly (measured 13 Nov 2026: `domain/util.rs` has `uuid_v4`, `random_hex` and `now_ms`, `runs.rs` calls `uuid_v4` twice, and `Instant::now` or `SystemTime::now` appear 15 times in `application/`: `edit_stats`, `attachments`, `one_shot`, `voice_planner`, `log`, `agent_groups/activity`). The budget `core-ambient-calls` (`core_purity::ambient_calls`, limit 17, only shrinks) counts `SystemTime::now`, `Instant::now`, `Uuid::new_v4` and `.exists()` in `service-core`'s sources (not `testing.rs`); the core-purity budget itself reads manifests only, and `service-core` is already in its registry through the `rca-core-crate-does-no-io` globs, so it is held to no I/O crate and no I/O tokio feature. Adapter crates (`opencode`, `speech`, `host`) are held by the ast-grep rule `rca-adapter-crate-names-no-adapter-or-api`: they name no other adapter crate and not `rca-service`.
- Target: the rules match the layer name anywhere in a use path; new rules forbid I/O in the inner rings and in `api`; ignores name files only; each rule has a planted-violation test; `arch:services` runs from each service package's `lint`. History: `docs/plans/rust-services/standard-crates.md:30-39`.

### Hexagonal CLI (`rust-cli`)

- Decision (23 Oct 2026, `docs/plans/wf-crate-split/plan.md`): wf is split along its seams into `wf-kit` (option parsing, the help engine, the one dispatcher, `wf_err!`, the repo root, the clock), `secrets`, `wf-bucket`, `pipeline`, `wf-tailnet`, `pipeline`, `deploy`, `rca`, `deploy`, `wf-harness` (the two device nouns together, over `harness-core`, `harness-browser` and `harness-android`, split on 25 Oct 2026), `wf-bench` and `wf-login`, with `wf` (`routes.rs`, the usage row, dead-refs, knowledge, the e2e runners) as the composition root and `wf-testkit` as the shared test kit. This replaces the `wf-core`/adapters target of `docs/plans/hexagonal-architecture/spec.md` (W1-W9 and open question 12). Cargo's dependency graph, which Nx follows, is the layer wall: a crate depends only on the crates below it, so an edit reruns the crates built on it and no others.
- Rule: a crate owns its ports and ships their doubles behind its feature `testing`; there are no `-mocks` or `-impl` siblings. Each lib has `[lib] test = false` and `doctest = false` and a thin test binary `src/bin/wf-<name>.rs` (about 6 lines over the one dispatcher, mounting only the commands its tests spawn); the crate's `tests/flow.rs` drives that binary through argv. `WF_BIN=<full wf> cargo test -p wf-<name> --test flow` is the parity oracle: the full `wf` serves every thin binary's argv, so a mounting that drifts from `routes.rs` fails it.
- CLI variant rule: a capability gets a port only where a crate's rules hold a decision worth a test (ship, test, check, device, ask/plan, secret). A thin command has no port: its handler calls the adapter, and the crate's flow test covers it.
- Today: no layer rule covers the modules inside a crate. wf is 13 crates and about 36k lines. Two port traits exist (`Device`, `clis/harness-core/src/infrastructure/device/mod.rs`, implemented by `harness-browser` and `harness-android` through `Platform`; the secrets `Backend`, `clis/secrets/src/infrastructure/secrets/backend.rs:111`). `wf check --budget` caps `wf-kit` at 1,200 lines (`wf-kit-lines`): every crate depends on it, so any addition reruns every flow test and needs three dependants.
- Target checks: ast-grep rules for `clis/` (a crate's pure modules do no I/O; a crate names no crate above it) and a `wf check --budget` entry that counts the I/O sites (`Command::new`, `std::fs`, `std::env`, `std::net`, `cli_http`) outside the modules that own them.

### Small tool (`ts-tool`; Rust variant: a `rust-cli` crate)

- `src/core/` holds the rules (domain and application merged) and takes its ports as parameters (`decide(payload, { rules, condition, approval, repoRelative })`). It imports only the core, `node:path`, `node:url` and `node:crypto`; never another node built-in (`node:fs` or bare `fs`), React, or the `process`/`window`/`document`/`location` globals, directly or through `globalThis`. `src/adapters/` implements the parameters. `src/ui/` exists only for a page. Entry files at the `src/` root are the composition roots. Rule: entry → {ui, adapters} → core.
- Rust variant (agent-config-sync): pure modules never import the shell (`fsx`, `sync`, `cli`); a temp checkout is the double.
- Today: the seams exist (`libraries/hook-runtime/src/dispatch.mjs` takes `run`), but I/O sits inside the guard module (`libraries/hook-runtime/src/adapters/guard.mjs`), and the browser harness is six packages, one per layer plus the page, whose walls `shamefullyHoist` (`pnpm-workspace.yaml:120`) makes porous. No check.
- Target checks: an oxlint override for `src/core/` and `src/ui/` run by each tool's `lint` (bare built-ins such as `fs` and `globalThis.process` included), ls-lint whitelists.

### Core library (`rust-lib` with `domain` and `application`)

- Pure modules, port traits, fakes behind a feature. An adapter that several consumers share is its own adapter crate (a shared adapter), not a feature of the core.
- Today: rca-core's port is `RunHost` (`libraries/rca-core/plugins/ladder/src/domain/run.rs:49`), and since 15 Nov 2026 the core does no I/O: its run-log file left it (only the ladder plugin's flow tests used it, as `libraries/rca-core/plugins/ladder/tests/flow/run_log_file.rs`), and the plugin's own `FileLedgerStore` is the one file store left; the core-does-no-io rule guards rca-core.

### Adapter library (`rust-lib` with `infrastructure`, or `ts-lib` with `adapters`)

- Flat modules over one outside system; no product rules. The consumer defines its own port over it. cli-http gets no `Transport` trait until a named flow test needs one: wf's use cases are tested over port fakes, and its adapters against loopback fakes (`testing.rs` (removed)).
- Tests are contract tests against a fake of the outside system (cdp: a fake Chromium; `@lib/browser-client`: a fake `WF_BIN` and a node:http server).

### App (`ts-app`)

- `app/`: expo-router. `_layout.tsx` files compose providers, install the logger and crash handler, and wire library ports to `lib/` adapters. Every other route file is a one-line re-export of a feature's `routes/*` module. `lib/`: platform shims, imported only by `app/`. The app reaches a feature only through its barrel, `routes/*` or `testing`; nothing under `features/` imports the app. The app holds no screen and no component: shell UI is `features/shell` (a presentation feature).
- Done 2 Dec 2026: the former `app-shell/` folder is gone. The drawer, native chrome bridge, navigation touch boundary, route logger, skin root and Buoy tools live in `frontend/mla-tamagui/features/shell` (`ts-feature`, rings `ui` and `state`), and the crash handler, run id, Buoy policy and Buoy router store live in `frontend/libraries/app-platform` (`ts-lib`, ring `adapters`). `frontend/mla-tamagui` is a `ts-app` with only `app/` and `lib/` of its own.
- Target check: a dependency-cruiser `ts-app` preset in the app's `lint`.

### Feature (`ts-feature`)

Target rings:
- `domain/`: entities, zod schemas, pure rules, bundled catalogues, and `domain/ports.ts` with one `<Feature>Ports` object. Imports only `domain/`, zod, contracts packages and `@lib/logging`.
- `data/`: adapters, each a factory `create<Tech><Port>(config, io?)` with an injectable `fetch`, `WebSocket` or storage. Imports `domain/` only. Network globals appear nowhere else.
- `state/`: use-case hooks and stores, plus `state/ports.tsx` (the context and `use<Feature>Ports()`, which throws outside its provider). Imports `domain/` only. A store may persist through zustand `persist` and AsyncStorage, which the flow harness stubs (`frontend/libraries/flow-test-harness/src/vitest/flowTestConfig.ts:67-68`).
- `ui/`: imports `state/` and `domain/`. A native view (WebView, Skia) is ui. Device services (clipboard, Linking, expo-updates) are called where used. The harness has no stub for them: in a flow test they run through react-native-web or the module's own web build. One becomes a port only when a test must drive or observe it.
- `di/`: the composition root, the only reader of `@lib/app-di`. Builds adapters from `@lib/app-config` values, merges overrides typed `Partial<<Feature>Ports>`, provides them through `state/ports.tsx`.
- `routes/`: the modules `app/` re-exports; `routes/_layout.tsx` mounts `di/` once. Imports `di/` and `ui/` only. A route whose screen reads `use<Feature>Ports()` sits under the one `app/` subtree whose `_layout.tsx` re-exports that layout; a shell flow test renders every feature route and fails on a missing provider.
- `testing/`: doubles and e2e fake servers; no production ring imports it. A fixture mode that ships in the product (leetcode's `EXPO_PUBLIC_LEETCODE_FIXTURES`, `di/fixtureOverrides.tsx:4-8`) stays in `data/`, and `testing/` re-exports it. `index.ts`: the barrel.
- Rule: routes → di → data → domain; routes → ui → state → domain; di → state. The public surface is the barrel, `routes/*` and `testing`. A feature imports no other feature and nothing from the shell. Old names map to rings: `contracts/`, `use-cases/`, `lib/` → `domain/`; `hooks/`, `integration/` → `state/`; `fixtures/` → `testing/`.
Where a new thing goes (an editor, a runner, a recorder):
- A feature's top level holds the ring folders (`domain/ data/ state/ ui/ di/ routes/ testing/`), the barrel and nothing else. No `core/`, `engine/`, `adapters/`, `helpers/` or `<capability>/` folder holds rings of its own: a folder named for a capability inside a feature is the mistake that `leetcode/code-editor/{core,engine,helperbars}` made.
- A capability is grouped inside each ring it touches, the capability as the sub-folder and the ring as the parent: `domain/editor/`, `data/editor/cm6/`, `ui/editor/`.
- Place a file by what it does, asking in this order: it touches I/O, a library or a native API → `data/`; a React hook or store → `state/`; a React view → `ui/`; wiring → `di/`; anything else, which is pure → `domain/`.
- A capability stays inside the feature that uses it. It becomes a `frontend/libraries/<name>` package only when a second feature needs it, or when it is a pure engine behind a port that needs no app code (`@lib/code-editor-api`). A library is built to its own role (core library, shared adapter, library with rules), and features never import each other, so a separate "editor feature" that the leetcode feature imports is not an option.
- An adapter over the library's own wire (the rpc adapters of `@lib/code-editor-api`) lives in the library; an adapter over a technology the app chose (CodeMirror behind `DocumentHost`) lives in the `data/` of the feature that composes it.

Today:
- Every feature but dashboards sits in `frontend/mla-tamagui/features/<name>`: in-app Nx projects (leetcode, tamil-writing) or workspace packages.
- The four package features check layers with the shared preset that the removed `PRESENTATION_LAYERS` table held (since replaced by `frontend/feature-kit/depcruise.presets.cjs`, whose ring names come from `package-types.json`): `domain` imports no layer; `data` imports `domain`; `state` imports `domain`, `data`; `ui` imports `domain`, `data`, `state`; files outside a layer are free. All four pass (21 Oct). coding-agent adds `integration` and counts `contracts/` and `fixtures/` as domain; service-report counts `contracts/` as domain. That chain puts the adapters (`data/`) under the application (`state/`, `integration/`); the target replaces it.
- The app's `lint` cruises leetcode, tamil-writing and dashboards in place with the `hexagonalFeature` preset (`frontend/mla-tamagui/.dependency-cruiser.cjs`) against a known-violations baseline that only shrinks; the old `arch` script is gone.
- leetcode's code editor follows these rules since 21 Nov (issue 86): pure editing code in `domain/editor`, the CodeMirror page and host in `data/editor/cm6` behind the feature's `EditorBridgePort` (the container supplies it, the view asks `useLeetCodePorts()`), the settings store in `state/editor`, the view and toolbars in `ui/editor`. The `widgets` escape hatch of the feature map is no longer used.
- leetcode is the composition reference: `LeetCodePorts` (`features/leetcode/domain/ports.ts:143`) is built once in `frontend/mla-tamagui/features/leetcode/di/LeetCodeContainer.tsx` (:12, :51-59), mounted once in `routes/_layout.tsx`, read with `useLeetCodePorts()`, which throws outside the provider (:42-48). It has no `domain/` yet.
- The test seam is `useDependencyOverrides(key)` (`frontend/libraries/app-di/src/index.tsx:31-36`); keys and shapes are in `docs/solutions/testing/flow-tests-mount-whole-routes.md`. Outside leetcode it is read in ui, state and integration files (coding-agent `ui/ThreadListScreen.tsx:102`, `ui/DispatchRunScreen.tsx:56`, `integration/useGateway.ts:25`; service-report `state/useHealthReportHistory.ts:33`; dashboards `AgentsDashboardScreen.tsx:226`, `InfraDashboardScreen.tsx:229`) and in dev-tools' dead `di/useDevToolsRuntime.ts:7`, never in a live composition root.
- `ui` imports `data/` in coding-agent (4 files), tamil-writing (4) and leetcode (2, exempt).

Target checks: a `ts-feature` dependency-cruiser preset (every module sits in a ring, the ring rules, only `di/` composes, feature is a leaf, `no-circular` as error) in each feature's `lint`, the app's `lint` cruising the in-app features in place of the `arch` script, and an oxlint ban on network globals outside `data/`.

### Presentation feature (`ts-feature` with `state ui routes`)

`ui/`, `routes/` and optional local `state/`; no domain, data, di or ports. It carries the other rings of `ts-feature` with its first backend call, persisted store or business rule. Today settings fits and passes the shared preset. dev-tools is a presentation feature only until the open question on dissolving it into the app shell is answered.

### Contracts (`rust-lib` with `domain`, or `ts-lib` with `core`)

Rust: `domain/` of serde types and `testing/` of golden fixtures (the flat crates move their `src/*.rs` into `domain/`). TypeScript: a `ts-lib` with `core/` of zod schemas and inferred types and `testing/`; zod is the only dependency; no React, React Native, node built-ins or I/O. It exists only while two or more packages consume it; otherwise its schemas belong in the consumer's `domain/`. A wire contract that a Rust service mirrors carries golden JSON fixtures that zod and serde both parse (today `backend/remote-chat-agent/core/src/domain/types.rs` mirrors `@app/remote-chat-agent-contracts` with no check).

### Pure library (`ts-lib` with `core` and `testing` only)

`core/` and `testing/` behind a barrel; no ports, adapters or DI; imports only relative modules and an allow-list of pure dependencies (zod, estree types, react for `@lib/app-di`). No node built-ins, React Native, Expo, globals or workspace packages. Unit tests only. `@lib/app-config` joins as a pure `resolveAppConfig({ env, ... })`; the literal `process.env.EXPO_PUBLIC_X` reads, which Expo inlines only when written out, move to the app's composition root.

### Library with rules (`ts-lib`)

- Core (types, rules, functions or hooks taking ports as parameters), ports named after the need (`KeyValueStorage`; no port for a device service with one call site), adapters (the only files that import Expo modules or AsyncStorage, or touch `fetch`, `window` or `process.env`; platform forks live here), testing exported as `./testing`. The host app is the composition root. Existing folder names map to roles in each library's dependency-cruiser config.
- Between packages: no library imports `frontend/mla-tamagui`; a hexagonal library may import `@lib/logging` only, plus the libraries it names in its depcruise `libraries` option (`@lib/code-editor-api` names `webview-rpc`, and only its adapters and testing ring import it); the layout check allows the type-level edge, the preset narrows it to the named package.
- Today: `@lib/logging` already has ports; no library has a layer check, and six frontend libraries have no `lint` script.

### Component library (`ts-lib` with `core` and `ui`)

`theme/` → `primitives.tsx` and `icons.ts` → `ui/` → `composites/`; `lib/` is a leaf. `primitives.tsx` is the single door to tamagui and `icons.ts` the single door to lucide (`frontend/.oxlintrc.json:62-71`). Not hexagonal: the components are the delivery, with `testing/` for the harness doubles of its stores and sources. Its two I/O touches are chosen by file fork, with no port: key-value storage (`lib/keyValueStore.ts`, plus a `.native.ts` over AsyncStorage as target, because the persisted stores hydrate at import, before the host could inject anything) and the keyboard source.

### Test harness (`ts-lib` with `adapters`)

A driver API, native-module stubs, and the vitest host wiring as composition root. It stays feature-agnostic: it never ships a feature's doubles and never imports app or feature code. Today `@lib/flow-test-harness` still exports leetcode's audio and voice fakes.

### Database package (`db-package` with `db-ts`)

A database is a package under `dbs/<name>`: its own Cargo workspace (`dbs/Cargo.toml`), released to the `mla` registry and consumed by version, with a `ts/` side that is a pnpm workspace member. Owner decision of 9 Dec 2026 (issue 127, section D): database models (SeaORM entities and migrations, ts-rs types, Zod schemas) live only under `dbs/`, and each package is the one home of its Rust ORM, its generated types and its Zod, imported by `clis/`, the frontend and the backend.

```
dbs/<name>/
  Cargo.toml          arch type db-package; [package.metadata.arch]
  src/domain/         pure records of the tables, the ts-rs export; no I/O crate
  src/application/    ports, report assembly, regression rules, the open() constructor traits; no I/O crate
  src/infrastructure/ SeaORM entities, migrations, the repositories behind the ports
  src/testing/        in-memory doubles behind the `testing` feature (when the package has any)
  bindings/*.ts       ts-rs output, committed; one file per exported type
  ts/                 arch type db-ts, `@db/<name>`, private at 0.0.0
    src/schema/       one generated Zod schema file per binding, a generated barrel, and hand-written envelope files
    src/testing/      fixtures that parse against the schemas
    src/index.ts      the entry consumers import
```

- **Direction.** `infrastructure -> application -> domain`, checked as for `rust-lib`. A consumer (a CLI, a service, the app) imports `application`, the `open()` constructor and the `ts/` entry `@db/<name>`, never `infrastructure` (`store-infrastructure-stays-inside-its-crate`, from `crateSurfaces`), and no one outside `dbs/` writes an entity or a migration.
- **Generated, not written.** `bindings/*.ts` come from the Rust types (`cargo test` exports them), and `ts/src/schema/*.ts` from the bindings by `wf check --db-drift --write` (a `bigint` is `z.number()`, `T | null` is `.nullable()`, an `Array<T>` is `z.array`, a string-keyed map is `z.record`). A shape the generator does not know fails loudly. A hand-written file in `schema/` (the `perfReportEnvelopeSchema` that adds `"ok": true`) is left alone.
- **Drift.** `wf check --db-drift` fails on a stale, missing or orphaned schema; with `--bindings` it also re-exports the bindings from the Rust types into a scratch directory and fails when `bindings/` differs; `--write` fixes both. It runs in lefthook (job `db-drift`, on a change under `dbs/`) and as the gated budget `db-drift-violations`.
- **Versions.** `dbs/<name>/ts` is a TypeScript library under `docs/solutions/architecture/library-versioning.md`: `private`, `0.0.0`, consumed as `workspace:*`. Adding a package here is the one allowed TypeScript package outside `frontend/` (`wf check --ts-packages` skips `dbs/*/ts`).
- **Tests.** The `schema` ring holds a unit test that parses the `testing` fixtures (Given/When/Then); the Rust rings follow `rust-lib`.

### Config and data (`config`); glue is not a package

`config` has no rings: flat files, no decision. Glue (a script that only sequences other programs) is not a package: one file per entry point, and a decision in it moves into wf (root rule: capability goes in a `clis/*` package) or into a `small-tool`. Config is guarded by format checks and static contract tests owned by a package.

## Where each rule runs today

| Rule | Tool and config | Command | Pre-commit | CI pipeline |
| --- | --- | --- | --- | --- |
| Rust layer direction | ast-grep, `backend/arch-rules/` | `pnpm run arch:services` | when a matching file is staged (`lefthook.yml:41-44`) | no |
| Rust folder layout | ls-lint, `.ls-lint.yml` | `pnpm run arch:services` | same | no |
| Rust `core` cannot use `rs`, axum, reqwest | Cargo | any build | compile | yes |
| Rust `core` names no I/O crate and builds tokio without `fs`, `net`, `process`, `signal`, `io-util` (the workspace tokio carries none either) | manifests read by `clis/pipeline-architecture/src/infrastructure/core_purity.rs`, the `backend-core-io-violations` budget | `wf check --budget` | every commit | yes, with the budget in `wf check --staged` |
| Package-feature layers | dependency-cruiser, `frontend/feature-kit/depcruise.presets.cjs` | each package's `lint` | no (gap below) | yes, typecheck-lint-unit-tests (`clis/pipeline/src/infrastructure/test_plan.rs:19`) |
| What may live in a ring (`ringContent`): Rust rings name no I/O crate, SeaORM stays in `infrastructure`, store crates are used through `domain` and `application`; TypeScript `.tsx` and I/O libraries by ring | ast-grep `backend/arch-rules/{domain,application}-uses-no-io-crate.yml`, `entities-and-migrations-live-in-infrastructure.yml`, `store-infrastructure-stays-inside-its-crate.yml`; dependency-cruiser rules `tsx-only-in-ui-routes-di-testing` and `io-library-only-in-data`; `wf check --layout` pass `content` | `pnpm run arch:services`; each package's `lint`; `wf check --layout` | when a matching file is staged (the rule, the manifest and the rule tests are in the `service-architecture` glob and in the `archRules` Nx inputs) | no |
| in-app feature layers and the shell | dependency-cruiser presets, `frontend/mla-tamagui/.dependency-cruiser.cjs` | `pnpm --filter mla-tamagui run lint` | `wf check --staged` | yes |
| No `vi.mock` in flow tests | oxlint, `frontend/.oxlintrc.json:125-135` | the package's `lint` | where that lint runs | yes |

Nothing checks: tamil-writing, dashboards, the app, feature entry points and cross-feature imports, `frontend/libraries`, `libraries/`, `tooling/` or `clis/`.

Pre-commit gap: `wf check --staged` runs the `lint` of the package that owns each staged file, found through a fixed list of parent directories (`clis/pipeline/src/infrastructure/verify.rs:285`). The list has no `frontend/mla-tamagui/features` or `frontend/libraries` entry, so a feature-package file falls to the app's `lint`, which skips the package directories (`frontend/mla-tamagui/package.json:12`), and a `frontend/libraries` file falls to the root `lint`, which skips `frontend/**` (`package.json:14`). It also runs `lint` only for staged JavaScript and TypeScript files (`verify.rs:167-169,364-365`): a staged `.rs` or `.yml` file reaches no package `lint`, only lefthook's `service-architecture` glob job. Target: owners come from the pnpm workspace listing `clis/pipeline/src/infrastructure/verify.rs` already reads for typecheck and tests.

- **No crate declares a workspace crate its sources never name** (`wf check --unused-workspace-deps`, part of `wf check --budget`; `clis/pipeline-architecture/src/infrastructure/workspace_deps.rs`). Such an edge reruns the dependant whenever the dependency changes, and there is no allowance list. The blast-radius budget (a per-crate radius, and no edge from a low-level crate to a heavy one) was retired on 15 Nov 2026 by the owner's decision: how far a change reaches is limited by versioning a library (`libraries.json`), not by a budget on the monorepo graph.

## Ring content

`ringContent` in `clis/pipeline/data/package-types.json` says, per package type and ring, what may live there. The rule bodies are generated from it (`wf check --layout --write`, regions `ast-grep-forbid` and `ring-content`), so a list is edited in one place.

- Rust `domain/` names none of `std::fs`, `std::net`, `std::process`, `std::env`, `tokio`, `sea_orm`, `sea_orm_migration`, `sqlx`, `reqwest`, `axum` (rule `domain-uses-no-io-crate`, in every spelling: `use`, a path in code, a type path, a `use` list). `application/` names none of the same except that `tokio` is banned only for `fs`, `net`, `process`, `signal` and `io` (`application-uses-no-io-crate`; it also keeps `application-does-not-reach-outward`). A `mod tests` is exempt, as in `inner-rings-do-no-io`.
- `DeriveEntityModel`, `DeriveMigrationName`, `MigrationTrait`, `MigratorTrait`, `sea_orm::entity` and the `sea_orm_migration` crate appear only in the `infrastructure/` ring of a `db-package` under `dbs/` (`entities-and-migrations-live-in-infrastructure`, generated for every Rust package except the `db-package` type). The service stores (`conductor-serve`, `t3-store`, `rca-serve`) hold none of it (they use sqlx directly), so there is no exemption.
- A consumer of `ci-store` or `perf-store` (`crateSurfaces` in the manifest) names their `domain` and `application` only, never `infrastructure` (`store-infrastructure-stays-inside-its-crate`).
- A hexagonal CLI keeps its `.rs` files at `src/` root only as `lib.rs`, `main.rs`, `testing.rs` or in `bin/`, and everything else inside `domain/`, `infrastructure/` or `testing/` (pass `content` of `wf check --layout`; the other Rust types already had this through `allowedRoot`).
- TypeScript features: `.tsx` files only in `ui/`, `routes/`, `di/`, `testing/`, a widget, a test or the barrel (`tsx-only-in-ui-routes-di-testing`); `expo-file-system`, `react-native-fs`, `expo-secure-store`, `@react-native-async-storage/async-storage`, `axios` and `ky` only from `data/` (`io-library-only-in-data`).

Shrink-only baselines today (each goes when its code moves): 3 `ignores` of `domain-uses-no-io-crate` (`tokio::sync` channels in `exec-channel/remote.rs`, `group-state/change_log.rs`, `group-terminal/meta.rs`), 2 of `store-infrastructure-stays-inside-its-crate` (`wf-bucket` builds the SQLite stores through `infrastructure`), 29 `content` entries of `layout-known.json` (26 verb files and folders in `clis/mimic/cli`, `clis/electron-run/src/run.rs`, `clis/conductor-serve/src/application`), and dependency-cruiser baselines of 40 (app: `state/ports.tsx` context providers in tamil-writing, leetcode and dashboards, leetcode `data/runner` and `ExpoAudioRecorderAdapter` `.tsx` files, nine leetcode stores that read AsyncStorage from `state/`), 6 (coding-agent) and 2 (shell).

Still open: a global `fetch` is not an import, so the I/O rule for TypeScript cannot see it; the Rust bans are by name, so an I/O crate behind a re-export in another crate passes; `application/` may still use any crate that is not on the list (serde, anyhow), not only `domain`, `std` and its ports; modules inside a crate and `clis/` crates' ring contents beyond these rules are not checked; the pre-commit gap below for feature packages is unchanged.

## How to add a rule

- Put it in the owning package's `lint`, so CI's typecheck-lint-unit-tests stage runs it. No architecture rule lives only in a manual workflow.
- Make it reach pre-commit and the cache. `wf check --staged` runs a `lint` only when a staged file is JavaScript or TypeScript (`clis/pipeline/src/infrastructure/verify.rs:167-169,364-365`), so a rule over `.rs` or `.yml` files also needs its source, rule and test paths in the `service-architecture` glob (`lefthook.yml:43`). Its rule and test files must be inputs of that `lint` in `nx.json` (the `sharedGlobals` at `nx.json:7-17` hold none today), or a rule-only change replays a cached pass.
- Land it green with a ratchet: today's violations as named files (ast-grep `ignores`, or a dependency-cruiser known-violations baseline read with `--ignore-known`). Each migration unit deletes its own entries.
- Prove it fires: a planted-violation test with one bad and one good example per rule (`ast-grep test` over rule tests; dependency-cruiser's `cruise()` over planted fixtures). `ast-grep test` passes with zero tests, so the check also asserts `N passed` with N equal to the rule count.
- No Nx module-boundary rule. Nx stays for task caching (`nx.json`); its tags carry no rule.

## Tests per ring

Test types are those of `docs/solutions/testing/verification-ladder.md`. "Replaced by a stand-in" names what the test swaps out so it does not touch the real thing; "nothing" means the ring is tested against its real code.

| Ring | Test type | Replaced by a stand-in | Example |
| --- | --- | --- | --- |
| domain | unit | nothing | tamil-writing's glyph rules; `#[cfg(test)]` beside a Rust domain function |
| application | unit | the package's own port fakes | a leetcode-backend use case over `FakeLeetcode` and `FixedClock` (`backend/leetcode-backend/core/src/testing.rs`) |
| driven adapter | contract: one generic test runs against the stand-in and against the real adapter over a loopback server, a temp dir or a stub binary on `PATH`; flow when the transport is an object passed in. Both run in-process, so by `verification-ladder.md` neither is an integration test | the transport: an injected `fetchImpl` or storage stub, a temp dir, a loopback server, a stub binary | `@lib/browser-client` against a fake `WF_BIN` and an HTTP server (contract) |
| the built binary or image | integration: the real service started as it runs in production (its binary, process or image), with only the traffic to the services around it replaced; this is where the adapters are shown to reach their dependencies the expected way, a real one or a fake faithful enough to prove the mechanics | the services around it | `tests/blackbox` of the agent service; a package's `test:integration` script |
| composition root and driving adapters | flow | ports only, plus native modules the harness stubs | a route through `createFlowApp` with `overrides`; a service's `api::app` driven with `oneshot` over core fakes |
| ui (`ts-lib`, `ts-tool` pages) | one flow per exported screen or component family | ports only | a skin's screens rendered through `createFlowApp` |
| app and lib (`ts-app`) | one flow per route in `tests/` over each feature's `testing/` fakes; `lib/` shims by unit test | ports only, plus native modules the harness stubs | `frontend/mla-tamagui/tests/flow` |
| testing | a double passes the same contract test as the real adapter; a golden fixture is parsed by both zod and serde | nothing | `exec-testkit`'s fakes against the `agent-api-*` contract tests |
| the whole system | deployment verification, browser or Android e2e, runbook | nothing | `test:verify:deployed`; `e2e/editor-typing.lua` |

### Where tests live

A test lives in the ring it tests, so a staged path maps to one ring and the gate runs that ring's tests only (issue 117, A1). No test sits at a package root outside a ring.

| Package type | Unit | Flow | Contract (adapters) | Stand-ins |
| --- | --- | --- | --- | --- |
| `ts-feature`, `ts-lib`, `ts-tool` | `<ring>/__tests__/*.test.ts` for `domain`, `state`, `core` | `ui/__tests__/*.flow.test.tsx`: one per route; a wiring smoke in `di/__tests__/` | `data/__tests__/` or `adapters/__tests__/`: one contract test per port against the fake and the real adapter | `testing/` |
| `ts-app` | none | `tests/`: every feature route mounted through `createFlowApp`; the one root test folder allowed | none | none; it uses each feature's `testing/` |
| `rust-service`, `rust-lib` | `#[cfg(test)] mod tests` beside the code in `domain/` and `application/` | `tests/flow/`: the `api` ring, `oneshot` over core fakes | `tests/contract/`: the `infrastructure` ring against a loopback server, temp dir or stub binary | `testing/` (feature `testing`) |
| `rust-cli` | `#[cfg(test)]` beside the code in `domain/` | `tests/flow/`: the `bin` ring, one flow per command through argv with `wf-testkit` | `tests/contract/`: the `infrastructure` ring | `testing/` |

Integration tests are not in a ring: a package runs its `test:integration` script (a black-box suite that starts the real binary, process or image) at push and in CI, never at pre-commit. Existing files named `tests/integration*.rs` run in-process against the crate's API, so they are contract tests under this table and are to be renamed `tests/contract*` (issue 117, G1).

Scoped runs: TypeScript `vitest run <package>/<ring>/` (`test:unit:<ring>`); Rust `cargo test -p <crate> --lib <ring>::` for unit tests, `--test flow` and `--test integration` for the other two. Target check: `wf check --layout` fails a test file outside a ring (a planted-violation flow test).

### The smallest set per ring, and when it runs

A ring needs only the tests that fail when its own behavior breaks; a rule already covered by an inner ring's test is not tested again outside it.

| Ring | Package types | Smallest set | Runs at pre-commit when | Runs at pre-push and in CI |
| --- | --- | --- | --- | --- |
| domain | TypeScript feature, Rust core | one unit test per rule and edge case (`#[cfg(test)]` beside a Rust function) | a `domain/` file changed (Rust: `cargo test --lib -- domain::` of that crate) | always for the package |
| application | Rust core | one use-case test per behavior over the package's port fakes | an `application/` file changed: `cargo test --lib -- application::` of that crate | with the crate's tests when `application/` or `domain/` changed |
| data | TypeScript feature | one contract test per port, run against the fake and the real adapter | a `data/` file changed | when `data/` or `domain/` changed |
| state | TypeScript feature | one hook test per behavior, over port fakes | a `state/` file changed | when `state/` or `domain/` changed |
| ui | TypeScript feature | one flow per route, never one per component | a `ui/` file changed | when `ui/`, `state/` or `domain/` changed |
| di | TypeScript feature | one wiring smoke: the composition root boots with the real adapters | a `di/` file changed | when any ring below changed |
| routes | TypeScript feature | covered by the ui flow of the route it mounts | a `routes/` file changed | when `ui/` or `di/` changed |
| adapters | TypeScript library | one contract test per adapter, as for `infrastructure` | arch rules only | with the crate's or package's tests when `adapters/` changed |
| bin | Rust | one thin-binary flow per command (a CLI spawns its `src/bin` through argv) or the service's assembly function | arch rules only | with the crate's tests |
| core | TypeScript library | unit tests as for `domain`: one per rule and edge case | a `core/` file changed | with the package's tests |
| ports | TypeScript library | types only, no tests; a port is exercised through the adapter contract test | arch rules only | with the package's tests |
| testing | every ring package | no tests of its own; a double is exercised by the rings that use it, and by one contract test against the real adapter | the ring's arch rule only | with the package's tests |
| infrastructure | Rust | one contract test per adapter against a loopback server, temp dir or stub binary | arch rules only | with the crate's tests when `infrastructure/` changed |
| api | Rust service | one `oneshot` flow per route over core fakes | arch rules only | with the crate's tests when `api/` or the core changed |

The Rust `infrastructure`, `api` and `bin` rings run no tests at pre-commit: the staged gate runs the architecture rules (ast-grep, ls-lint) and the budget scan, plus `cargo test --lib` filtered to the `domain::` and `application::` rings of each crate with a staged file in them (`rust_ring_gate`); `wf test run --stage` runs each crate's tests at push through the Nx graph. A pipeline flow test fails when a ring of these package types has no row in this table.

At pre-commit a change runs lint and unit tests of the layer it touched, plus the contract tests (`data`, `adapters`) of the layers that import it. The other layers that import it run at pre-push and in CI, so a domain edit does not rerun every consumer on each commit. The typecheck stays package-wide, so a type break in a consumer still fails the commit.

- A unit test never mounts a route, starts a server or binary, or spawns a process.
- A flow test boots the real composition root; its only injection is at ports. Frontend: `overrides: { '<key>': Partial<Ports> }` read by the composition root. Rust: the assembly function `main` calls, with core fakes and config passed as a struct. wf: each crate's flow tests spawn its thin binary through argv (the crate-split decision D1; the in-process `run(argv, world, io)` of the older spec is dropped), with the outside world doubled by `wf-testkit` and by the doubles of the crate that owns the port. Target for small tools: the entry function with fake adapter parameters.
- Doubles live with the port's owner, never in a production ring and never as an env switch in production code.
- No `vi.mock` of a project module in a flow test (oxlint rejects it, `frontend/.oxlintrc.json:126-134`). The target adds oxlint bans on `vi.spyOn` in flow tests and on `vi.mock` in library tests; neither is checked today.

### Which ring change triggers which check (TypeScript features)

Nx targets of an in-app feature are scoped by ring, so a change reruns only the checks that can see it. Each ring-scoped target carries a `ring:<name>` tag beside its lane tags (`on:node`, `run:checks` or `run:flow`); a lane is the set of `on:*` and `run:*` tags only, so the ring tag never changes a lane. The rows are what `ringTrigger` in `clis/pipeline/data/package-types.json` says and what `wf check --layout` enforces (`triggers` and `flowPlacement` passes).

| Change in | lint | unit (`test:unit:<ring>`) | flow (`test:flow:<ring>`) | e2e (browser, Android, iOS) | typecheck |
| --- | --- | --- | --- | --- | --- |
| domain | `lint:domain` | domain, data, state, ui, di | no | no | whole package |
| data | `lint:data` | data, di | no | no | whole package |
| state | `lint:state` | state, ui, di | no | no | whole package |
| ui | `lint:ui` | ui, routes | `test:flow:ui`, `test:flow:routes` | yes | whole package |
| di | `lint:di` | di, routes | `test:flow:di`, `test:flow:routes` | yes | whole package |
| routes | `lint:routes` | routes | `test:flow:routes` | yes | whole package |
| testing | `lint:testing` | data (and any ring that lists it) | the flow targets that list it | yes | whole package |

What each unit target reads: `domain` reads domain; `data` reads data, domain, testing; `state` reads state, domain; `ui` reads ui, state, domain; `di` reads di, data, state, domain; `routes` reads routes, ui, di. A flow target reads outer rings only (ui, di, routes, and the doubles in `testing/`), never domain, data or state. The e2e targets read the feature through the named input `outerRings`, which each feature project defines as its production files minus its inner rings. Every target keeps `^production`, `^outerRings` or `^native` for dependency packages, so a library change still triggers it. `check:imports` reads every ring, and the typecheck (the app's `tsc`, a package feature's own) stays unsplit because types cross rings.

The tradeoff: a domain, data or state change alone no longer reruns flow or e2e tests; the unit tests of those rings and of the rings above them are the net. A flow test is therefore a test of the outer rings: a `*.flow.test.*` file in `domain/`, `data/` or `state/` (or a sub-feature's) is a `flowPlacement` finding. One that renders moves under `ui/` (the moved ones sit in `ui/__tests__/<origin ring>/`); one that does not is renamed `*.test.*` and stays in its ring. A ring with flow tests but no `test:flow:<ring>` target is a `triggers` finding.

## Which rings still lack their tests, and the check that holds the line

Each package type names the kind of test its rings need (`ringTests` in `clis/pipeline/data/package-types.json`, the same kinds as the tables above: `unit`, `contract`, `flow`). `wf check --layout` has a `tests` pass: a ring directory that exists and holds no test of its kind is a finding. TypeScript: a `*.test.*` file anywhere in the ring. Rust: a `#[test]` in the ring for `unit`; for `contract` and `flow` a `#[test]` in the ring or a file or folder of the crate's `tests/` named `contract*` (the older `integration*` counts) or `flow*`. The findings that existed when the pass was introduced (58, 2 Dec 2026) are recorded in `clis/pipeline/data/layout-known.json`; the file only shrinks, so a new ring without its test fails the check and a test that lands removes its entry. The commit that introduced the pass was allowed to record the existing gaps once (`passes` in the known file).

What the check cannot see: that a test is a good one, or that a flow or integration journey exists. It proves that no layer has no test of its kind; the journeys are the integration and e2e tiers above, which sit outside the rings.

The gaps still open are the `tests` entries of `clis/pipeline/data/layout-known.json` (listed by package in issue 117, G1, with a box each); adding a test in the ring and running `wf check --layout --write-known` removes its entry.

## Retired

- **The "Clean architecture standard"** (`docs/archive/README.md` and its summary `clean-architecture-standard.md` beside it). Its five roles `contracts ← data ← use-cases ← delivery ← di` and "contracts, not domain" gave way to domain/application/adapters, which the Rust services and features already use. Kept from it: factory functions instead of classes, and the composition root that builds the graph while the entry point runs it.
- **Two-tier DI** (`dataContainer` plus `useCasesContainer`): built in the TypeScript packages (`src/di/useCasesContainer.ts` in leetcode-backend, vm-gateway, agent-config-sync, env-bootstrap, infra-ops, secrets and vnc-auth-capture) and removed with that TypeScript between 4 and 9 Oct (for example `af6d6b504`, `9b03b119d`, `a0595f138`). No current package uses it. leetcode has one container plus the override seam; the target gives every hexagonal feature the same.
- **Nx module boundaries** (`enforce-module-boundaries`, `scope:*` and `layer:*` tags): enforced at `error` through ESLint and `nx.json` `depConstraints` until `923d53408` (4 Oct) removed both; no such rule exists today. Rules live in dependency-cruiser, ast-grep, ls-lint, oxlint and Cargo.
- **Package per layer**: pnpm hoisting makes the walls porous; a TypeScript layer is a folder checked by lint.
- **The Feature Triad** (contracts, `-impl` and `-mocks` siblings): a feature is one package whose doubles ship from its `testing` entry.
- **convention-lint and the dropped lint rules** (`root.test-tier-matches-layer`, `root.test-smells-clean`, `no-direct-io-in-feature-ui`, `thin-route`): the tooling is gone; their intent is in the target checks above.
- **"The slim wf: hexagonal, one esbuild bundle"** (`docs/plans/greenfield/requirements.md:269`): wf is a set of Rust crates (`clis/wf-*`); its target is a `rust-cli` crate.
- **The five package categories** (`ui-feature`, `backend-service`, `cli-tool`, `eslint-plugin`, `pure-logic`, goal `docs/goals/2026-08-22-coverage-debt-and-browser-consolidation.md`): superseded by the eight package types above.
- **The other files in `docs/archive/README.md`** are history; where one disagrees with this doc, this doc wins. Three hold concepts this list retires or keeps: `two-tier-di-containers.md` and `feature-triad.md` (retired above) and `di-builds-graph-app-boots-it.md` (kept: the composition root builds the graph, the entry point runs it). `cycle-avoidance-patterns.md` and `splitting-writes-not-state.md` still teach the retired feature chain with `data/` below `state/`.
