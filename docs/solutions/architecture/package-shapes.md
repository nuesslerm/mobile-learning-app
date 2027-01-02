---
title: Package shapes — the table of package types that `wf check --layout` enforces
date: 2026-11-16
category: architecture
module: clis/pipeline
problem_type: architecture_pattern
component: development_workflow
severity: low
tags: [architecture, package-types, layout, generated]
applies_when:
  - "adding a package, or choosing its package type"
  - "changing what a package type requires, allows or forbids"
related_components: [tooling]
---

# Package shapes

Every package opts in with `[package.metadata.arch] type = "..."` in `Cargo.toml` or an `arch` key in `package.json`. `wf check --layout` reads `clis/pipeline/data/package-types.json` and checks each package's placement and dependency edges against its type. A pass proves shape and edges only, not behaviour. The reasoning behind the types is in `hexagonal-architecture-by-package-type.md`; the layer names every type moves to (17 Dec 2026), their roles and the manifest changes that rename needs are in [`clean-architecture.md`](clean-architecture.md). The table shows the manifest as it is today.

The table below is generated from the manifest: edit the manifest, then run `wf check --layout --write`. `wf check --layout` fails on drift, in lefthook (pre-commit) and in the Architecture workflow.

<!-- BEGIN generated:shape-table -->
| Type | Ecosystem | Pure | Rings (may import) | Ring content | Required | At the root | Forbidden | May depend on | May dev-depend on |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `rust-service` | rust | no | domain; application -> domain; infrastructure -> application, domain; api -> application, domain; testing -> domain, application | `domain` names none of 10 I/O paths; `application` names none of 14 I/O paths; SeaORM entities and migrations only in `infrastructure` | `lib.rs or main.rs`, `domain or application or api or infrastructure` | `lib.rs`, `main.rs`, `compose.rs`, `ports.rs`, `testing.rs` | none | `rust-service`, `rust-lib`, `db-package` | `rust-lib` |
| `rust-lib` | rust | no | domain; application -> domain; infrastructure -> application, domain; testing -> domain, application, infrastructure | `domain` names none of 10 I/O paths; `application` names none of 14 I/O paths; SeaORM entities and migrations only in `infrastructure` | `lib.rs`, `domain or application or infrastructure or testing` | `lib.rs`, `testing.rs`, `bin` | none | `rust-lib`, `rust-service`, `db-package` | `rust-lib` |
| `db-package` | rust | no | domain; application -> domain; infrastructure -> application, domain; testing -> domain, application, infrastructure | `domain` names none of 10 I/O paths; `application` names none of 14 I/O paths; SeaORM entities and migrations only in `infrastructure` | `lib.rs`, `domain`, `application`, `infrastructure` | `lib.rs`, `testing.rs` | none | `db-package`, `rust-lib` | `rust-lib` |
| `rust-cli` | rust | no | domain; application -> domain; infrastructure -> domain, application; testing -> domain, application, infrastructure | `domain` names none of 10 I/O paths; `application` names none of 14 I/O paths; SeaORM entities and migrations only in `infrastructure` | `lib.rs or main.rs` | `*` | none | `rust-cli`, `rust-lib`, `rust-service`, `db-package` | `rust-lib` |
| `ts-feature` | ts | no | domain; data -> domain; state -> domain; ui -> domain, state; di -> domain, data, state; routes -> di, ui; testing -> domain, data, state, ui, di, routes | `data` may hold .tsx files; `data` may hold I/O libraries; `state` may hold .tsx files; `state` may hold I/O libraries; `ui` may hold .tsx files; `di` may hold .tsx files; `routes` may hold .tsx files; `testing` may hold .tsx files | `index.ts or index.tsx`, `domain or data or state or ui or di or routes` | `index.ts`, `index.tsx`, `__tests__`, `__mocks__`, `project.json` | none | `ts-lib`, `db-ts` | `config` |
| `ts-lib` | ts | no | ports; core -> ports; adapters -> core, ports; ui -> core, ports; testing -> core, ports, adapters, ui | none | `index.ts or index.tsx or index.mjs`, `ports or core or adapters or ui` | `index.ts`, `index.tsx`, `index.mjs`, `index.d.mts` | none | `ts-lib` | `config` |
| `ts-design-system` | ts | no | ports; core -> ports; adapters -> core, ports; atoms -> core, ports; molecules -> atoms, core, ports; organisms -> molecules, atoms, core, ports; testing -> core, ports, adapters, atoms, molecules, organisms | none | `index.ts or index.tsx`, `atoms or molecules or organisms` | `index.ts`, `index.tsx` | none | `ts-lib` | `config` |
| `db-ts` | ts | no | schema; testing -> schema | none | `index.ts`, `schema` | `index.ts` | none | none | `config` |
| `ts-tool` | ts | no | core; adapters -> core; testing -> core, adapters | none | `index.ts or index.mjs`, `core or adapters` | `index.ts`, `index.mjs`, `index.d.mts` | none | `ts-lib` | `config` |
| `ts-app` | ts | no | app -> lib; lib | none | `app or lib` | `*` | none | `ts-feature`, `ts-lib`, `db-ts` | `config` |
| `config` | ts | no | none | none | none | `*` | none | none | none |
<!-- END generated:shape-table -->
