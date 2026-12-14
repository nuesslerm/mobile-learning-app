---
title: The RCA chain and where an agent CLI may run
date: 2026-12-14
category: architecture
module: backend/remote-chat-agent
problem_type: architecture_pattern
component: tooling
severity: medium
applies_when:
  - "code in rca-service dials an agent CLI server (opencode serve)"
  - "a compose file or image map names an opencode, claude or codex container next to rca-service"
tags: [rca, rca-exec, rca-service, betterstack, sqlite]
---

# The RCA chain and where an agent CLI may run

## Guidance

- The chain: `rca-code` or a UI (T3 Code, Orca, Conductor) → `rca-service` → `rca-exec` → the `claude`, `codex` and `opencode` CLIs. `rca-code` talks to `rca-service` directly over the agent API (`runs.ask`); the UIs go through `t3-serve`, `orca-serve` or `conductor-serve`; `rca-serve` is the mobile gateway.
- No agent CLI and no `opencode` container runs on or beside the `rca-service` VM, and the service never dials one. Only `rca-exec` starts a CLI (it starts `opencode serve` itself, on loopback, with the credential in that process's environment).
- A one-shot model call (voice planner, Tamil check, image description) is `runs.ask` on the ladder, in-process `runs::run`; a file, an image included, rides along as `files`. Which CLI answers is the ladder's choice.
- Cleanup of CLI sessions: `rca-exec` executes it, `rca-service` decides when, `rca-code` or a UI sets the config or triggers it.
- Traces and metrics live in BetterStack and a local SQLite; an edit-stats row is a trace inside `rca-service`. Code that still reads or writes a remote table store (`service/src/infrastructure/ords.rs`, the edit-stats writer, the pool-cooldown ledger) is dead and gets removed.

## Why

The service had its own `opencode serve` container from before `rca-exec`'s bridge existed. That left two ways to reach a model and a container with a 5 GiB memory cap that the RCA-only Azure sizing was built around (`infra/azure/README.md`).
