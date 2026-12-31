---
title: rca — the service, the executor at the workspace host, and the phone mappers
date: 2026-11-19
category: architecture
module: backend/remote-chat-agent
problem_type: architecture_pattern
component: development_workflow
severity: medium
tags: [architecture, rca, rca-exec, t3-serve, orca-serve, agent-api]
applies_when:
  - "deciding where a piece of agent work runs (service, executor or mapper)"
  - "adding a phone app, a backend CLI or an executor action"
  - "setting up a machine whose project the phone should work on"
related_components: [tooling]
---

# rca: one service, executors at the workspace, mappers for the phone apps

Each client connects to its own mapper.

```
T3 Mobile         ──▶ t3-serve        ──┐
Orca Mobile       ──▶ orca-serve      ──┼──▶ rca-service ◀── rca-exec ──▶ claude / codex / opencode
Conductor Desktop ──▶ conductor-serve ──┘                    (workspace host)
```

| Process | Runs | Owns | Never |
| --- | --- | --- | --- |
| `t3-serve` (`clis/t3-serve`) | server side, beside the service | T3's phone protocol (pairing, its RPCs and events), mapped to `/agent/v1`; our stand-in for the real `t3 serve` | files, CLIs, credentials |
| `orca-serve` (`clis/orca-serve`) | server side | Orca's E2EE WebSocket RPC, mapped to `/agent/v1` | files, CLIs, credentials |
| `conductor-serve` (`clis/conductor-serve`) | loopback, beside Conductor Desktop | Conductor's desktop protocol, durable chat identity mapping and event projection over `/agent/v1` | agent execution |
| `rca-service` (`backend/remote-chat-agent`) | server side (the VM) | the agent API `/agent/v1`: threads, turns, queue, history, approvals and questions, git, terminals, catalog; the executor registry | a project's files; it never runs a turn's CLI |
| `rca-exec` (`clis/rca-exec`) | the machine that holds the project | the executor contract: files, git, commands, ptys, `cli_detect`, the CLIs' own logins, updates and account reads (`login_*`, `cli_update`, `codex_app_server_request`, `claude_account_request`; the token stays at the executor), starting the turn's CLI in the project folder, and keeping Codex's server process open (`session_open`, `session_send`) | thread state |

## A turn

1. The phone sends a message; the mapper calls `turn.start {thread, workspace, driver, model?, prompt}` on `rca-service`.
2. The service asks the executor attached for that workspace to start the CLI's live process (`session_open`, streamed) and writes to it (`session_send`); no CLI is started for a turn. Claude Code runs as one process for each thread (`session_open` with the thread's conversation, mode, model and tool-server flags) and a turn is a stream-json user message to it (`docs/solutions/architecture/claude-code-stream-json-protocol.md`); Codex's server runs once per workspace, the thread starts or resumes in it and the turn is a request to it (`docs/solutions/architecture/codex-app-server-protocol.md`); opencode's server runs once per workspace under a password only the executor holds, and the service reaches it through the executor's bridge, a session for each thread and a turn a `prompt_async` (`docs/solutions/architecture/opencode-server-protocol.md`).
3. `rca-exec` starts `claude`, `codex` or `opencode` in the project's root with the host's own credentials. The CLI edits files and runs commands with its own tools, on that machine.
4. Its output streams back; the service turns it into neutral events (`message.delta`, `tool.*`, `file.changed`, `turn.finished`) with a per-thread `seq` and pushes them to the subscribed mapper, which renders them as the app's events.
5. Approvals and questions (`approval_prompt`, `ask_user`) reach the service through its tool server `/mcp/<thread>`, which a remote host reaches with `AGENT_PUBLIC_URL` and the turn's bearer.

Why the CLI runs at the host (owner decision, 18 Nov; `docs/solutions/architecture/rca-client-parts.md`): intercepting a CLI's own tools does not work across the three CLIs (an ACP route was probed and does not intercept; Claude Code has no remote tool backend), so the CLI runs where the files are and the service only orchestrates.

## Words

- **Workspace**: a name for one project root, not a machine. One `rca-exec serve --workspace <id> --root <dir>` process serves one workspace; one machine can run several, and several machines can attach to one service. The executor id defaults to the workspace id (`--executor` sets another).
- **Driver**: `claudeAgent`, `codex` or `opencode`; `thread.create` and `turn.start` name it, with an optional `model`. `agents.detect` lists a driver's CLI only as the executor's `cli_detect` reports it, and omits a driver whose CLI is absent.
- **Mapper**: an adapter for one client protocol over the agent API. Each mapper owns its protocol and package; nothing in `/agent/v1` is shaped to one app.

## Running it

- On the project machine: install and sign in the agent CLIs, then `rca-exec serve --rca-url <service> --workspace <id> --root <dir>` with the service's bearer in the environment (`--secret-env`). Binaries are the `wf-latest` release.
- On the server: `rca-service`, `t3-serve`, `orca-serve` (the compose services of the rca project). The phone pairs with a mapper in its app.
- On the Conductor fixture Mac, `wf conductor-serve serve` connects the stock desktop harness to the native companion and RCA. See the [desktop runbook](../../runbooks/test-an-electron-app-offscreen.md#run-the-stock-desktop-against-rca).

## Where it is proved

- `rs/tests/flow/agent_threads.rs`: a turn over the socket, the real `rca-exec` and a scripted CLI started at the host's root.
- `rs/tests/flow/real_backends.rs`, run by hand (no workflow runs it): one real turn per CLI (pinned binary, its one credential) writes a file at the host and answers.
- `clis/t3-serve/tests/integration`, `clis/orca-serve/tests/integration`: the whole chain from the phone protocol down to `rca-exec`; their traces are the coverage evidence of `docs/plans/rca-parity/coverage/`.

## Open

- Provider logins (`provider.auth.*`) still run at the service, writing `/data/providers/<p>`; a turn uses the host's own login. Moving the login to the host needs a pty-driven login and a host-side credential probe (issue #83, R17 unit 3).

## The app's runs list

`POST /runs` records each one-shot run in `dispatch-runs.jsonl` beside the run log (a row at its start, one at its end with the lines of its turn in the shape the app's run screen parses; the newest 200 runs are kept). `GET /runs/list[?agent=&q=]` and `GET /runs/detail/<runId>` read it, with the service secret as `X-Bot-Secret` or `Authorization: Bearer`, which is the token the app already holds for the agent socket. The lines of a run appear when it ends, not while it runs: a run in progress shows in the list as running with no lines, and one that never wrote its end row (the service restarted) reads as finished after an hour. This replaced the `--live` tee to vm-ops-api's opencode-log (issue 115).
