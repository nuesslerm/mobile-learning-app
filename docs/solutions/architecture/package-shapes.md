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

Every package opts in with `[package.metadata.arch] type = "..."` in `Cargo.toml` or an `arch` key in `package.json`. `wf check --layout` reads `clis/pipeline/data/package-types.json` and checks each package's placement and dependency edges against its type. A pass proves shape and edges only, not behaviour. The reasoning behind the types is in `hexagonal-architecture-by-package-type.md`.

The table below is generated from the manifest: edit the manifest, then run `wf check --layout --write`. `wf check --layout` fails on drift, in lefthook (pre-commit) and in the Architecture workflow.

<!-- BEGIN generated:shape-table -->
| Type | Ecosystem | Pure | Rings (may import) | Required | At the root | Forbidden | May depend on | May dev-depend on |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `rust-service` | rust | no | domain; application -> domain; infrastructure -> application, domain; api -> application, domain; testing -> domain, application | `lib.rs or main.rs`, `domain or application or api or infrastructure` | `lib.rs`, `main.rs`, `compose.rs`, `ports.rs`, `testing.rs` | none | `rust-service`, `rust-lib` | `rust-lib` |
| `rust-lib` | rust | no | domain; application -> domain; infrastructure -> application, domain; testing -> domain, application, infrastructure | `lib.rs`, `domain or application or infrastructure or testing` | `lib.rs`, `testing.rs`, `bin` | none | `rust-lib`, `rust-service` | `rust-lib` |
| `rust-cli` | rust | no | domain; infrastructure -> domain; testing -> domain, infrastructure | `lib.rs or main.rs` | `*` | none | `rust-cli`, `rust-lib`, `rust-service` | `rust-lib` |
| `ts-feature` | ts | no | domain; data -> domain; state -> domain; ui -> domain, state; di -> domain, data, state; routes -> di, ui; testing -> domain, data, state, ui, di, routes | `index.ts or index.tsx`, `domain or data or state or ui or di or routes` | `index.ts`, `index.tsx`, `__tests__`, `__mocks__`, `project.json` | none | `ts-lib` | `config` |
| `ts-lib` | ts | no | ports; core -> ports; adapters -> core, ports; ui -> core, ports; testing -> core, ports, adapters, ui | `index.ts or index.tsx or index.mjs`, `ports or core or adapters or ui` | `index.ts`, `index.tsx`, `index.mjs`, `index.d.mts` | none | `ts-lib` | `config` |
| `ts-tool` | ts | no | core; adapters -> core; testing -> core, adapters | `index.ts or index.mjs`, `core or adapters` | `index.ts`, `index.mjs`, `index.d.mts` | none | `ts-lib` | `config` |
| `ts-app` | ts | no | app -> lib; lib | `app or lib` | `*` | none | `ts-feature`, `ts-lib` | `config` |
| `config` | ts | no | none | none | `*` | none | none | none |
<!-- END generated:shape-table -->
