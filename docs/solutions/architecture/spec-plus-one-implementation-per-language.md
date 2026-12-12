---
title: A helper that must behave the same in several languages is a spec, one implementation per language and one shared conformance suite
date: 2026-12-11
category: architecture
module: libraries/waits
problem_type: architecture_pattern
component: tooling
severity: medium
applies_when:
  - "a small helper (waiting, logging, retry) is needed in Rust, TypeScript and shell with the same behaviour and messages"
  - "a CLI exists only to give shell scripts one helper function"
  - "two copies of a helper have the same name in two languages and nothing says they agree"
tags: [libraries, waits, conformance, polyglot, shell, rust, typescript, issue-128]
---

# A helper that must behave the same in several languages is a spec, one implementation per language and one shared conformance suite

## Context

Issue 128 replaced every arbitrary sleep with a wait for the event. The helper existed three times: the Rust crate `waits` under
the CLIs folder, `@lib/waits` under the frontend libraries, and a shell front, a `wait` subcommand of the `wf` CLI. Nothing tied them together
except matching names, and the shell front had two faults: it was a whole CLI for one helper, and it could not run where `wf`
does not exist yet (the apt step, the benchmark setup). Those sites kept their sleeps.

## Guidance

Put the helper in `libraries/<name>/` with four parts:

1. `SPEC.md`: the operations, what each reports on a miss, and the polling rules.
2. One implementation per language under `rust/`, `ts/`, `sh/`, each idiomatic and each published the way its consumers take it (the `mla` registry for the crate, a workspace package for TypeScript, a sourceable file for shell).
3. `cases.json`: the conformance cases as data, `{ name, op, what, ..., script, expect }`, where `script` is what each call does in order and `expect` names the outcome and the exact message.
4. A runner per language that reads `cases.json` and asserts `expect` (`rust/tests/conformance.rs`, `ts/src/adapters/__tests__/conformance.test.ts`, `sh/conformance.sh`).

A new behaviour is a new case in `cases.json` first; an implementation that disagrees fails its own runner. The static check
(`wf check --waits`) treats `libraries/waits/` as the only place a timer may stand in for an event and points shell code at
`source libraries/waits/sh/wait.sh`.

Use this shape for small helpers whose contract is an interface: waits now, then the logger (a shared event and field schema,
static event names, variables as fields). Do not put a Rust core behind WASM or generated bindings for them: a binding
generator (UniFFI, wasm-bindgen) earns its build step when real logic, not an interface, must be bit-identical, and it still
leaves packaging to you.

## Why this shape

- It is how drivers of one specification in many languages stay aligned in practice: MongoDB's driver teams share one language-neutral test format and write one runner per driver, so a spec change is a change to the shared tests and every outdated driver fails ([The Polyglot's Dilemma](https://emptysqua.re/blog/polyglots-dilemma/)).
- DataStax's conformance harness does the same with a reference runtime that generates fixtures and a drift test, and updates every language in the same pull request ([conformance](https://datastax.github.io/ai-workbench/conformance)).
- Temporal generates contract code in several languages from one definition and documents where the languages still diverge ([Nexus nexgen](https://docs.temporal.io/nexus/nexgen)).
- One Rust core with generated bindings removes the duplicate logic but adds a build and packaging step, and the generator itself says it does not solve packaging ([UniFFI motivation](https://mozilla.github.io/uniffi-rs/latest/Motivation.html)). For a 100-line helper that cost is larger than the duplication.

## Prevention

- Run all three runners in CI: `cargo test -p waits` in `libraries/waits/rust`, `vitest run` in `libraries/waits/ts`, `bash libraries/waits/sh/conformance.sh`.
- A second language's behaviour that cannot be expressed in `cases.json` is a divergence: write it in `SPEC.md` next to the operation, not in one implementation's tests.
- Moving a registry crate does not move its consumers: they take it by version from `mla`; only `libraries.json` (`path`) and the release step know the folder.

## Related

- Issue 128 (the waits rollout) and `libraries/waits/SPEC.md`.
- [Hexagonal architecture by package type](hexagonal-architecture-by-package-type.md) for how the Rust and TypeScript packages are shaped inside.
