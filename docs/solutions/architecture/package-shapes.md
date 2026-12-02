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
| `rust-core` | rust | yes | domain; application -> domain; testing -> domain, application | `lib.rs`, `domain or application` | `lib.rs`, `testing.rs` | `api`, `infrastructure`, `main.rs` | `rust-core`, `rust-contract`, `rust-group` | `rust-testkit` |
| `rust-flat-core` | rust | yes | domain; testing -> domain | `lib.rs`, `domain` | `lib.rs`, `testing.rs` | none | `rust-core`, `rust-flat-core`, `rust-contract` | `rust-testkit` |
| `rust-rs` | rust | no | api; infrastructure | `lib.rs`, `main.rs` | `lib.rs`, `main.rs`, `compose.rs`, `ports.rs` | `domain`, `application` | `rust-core`, `rust-contract`, `rust-group`, `rust-flat-adapter`, `rust-single-hexagon`, `library` | `rust-testkit` |
| `rust-contract` | rust | yes | domain; testing -> domain | `lib.rs`, `domain` | `lib.rs`, `testing.rs` | none | `rust-contract` | `rust-testkit` |
| `rust-flat-adapter` | rust | no | domain; infrastructure -> domain; testing -> domain, infrastructure | `lib.rs`, `infrastructure` | `lib.rs`, `testing.rs` | none | `rust-contract`, `rust-core` | `rust-testkit` |
| `rust-group` | rust | yes | domain; application -> domain; testing -> domain, application | `lib.rs`, `domain or application` | `lib.rs`, `testing.rs` | none | `rust-contract`, `rust-core` | `rust-testkit` |
| `library` | rust | no | domain; infrastructure -> domain; testing -> domain, infrastructure | `lib.rs`, `domain or infrastructure` | `lib.rs`, `testing.rs`, `bin` | none | `rust-contract`, `library` | `rust-testkit` |
| `cli-crate` | rust | no | domain; infrastructure -> domain; testing -> domain, infrastructure | `lib.rs or main.rs` | `*` | none | `cli-crate`, `library`, `rust-contract`, `rust-core`, `rust-group`, `rust-flat-adapter`, `rust-single-hexagon` | `rust-testkit` |
| `rust-single-hexagon` | rust | no | domain; adapters -> domain; bin -> domain, adapters | `lib.rs`, `domain or domain.rs`, `adapters`, `bin` | `lib.rs` | none | `rust-contract`, `library` | `rust-testkit` |
| `rust-testkit` | rust | no | testing | `lib.rs`, `testing` | `lib.rs`, `bin` | none | `rust-contract`, `rust-testkit` | none |
| `ts-feature` | ts | no | domain; data -> domain; state -> domain; ui -> domain, state; di -> domain, data, state; routes -> di, ui; testing -> domain, data, state, ui, di, routes | `index.ts or index.tsx`, `domain or data or state or ui or di or routes` | `index.ts`, `index.tsx`, `__tests__`, `__mocks__`, `project.json` | none | `ts-lib` | `config` |
| `ts-lib` | ts | no | ports; core -> ports; adapters -> core, ports; ui -> core, ports; testing -> core, ports, adapters, ui | `index.ts or index.tsx or index.mjs`, `ports or core or adapters or ui` | `index.ts`, `index.tsx`, `index.mjs`, `index.d.mts` | none | `ts-lib` | `config` |
| `config` | ts | no | none | none | `*` | none | none | none |
<!-- END generated:shape-table -->
