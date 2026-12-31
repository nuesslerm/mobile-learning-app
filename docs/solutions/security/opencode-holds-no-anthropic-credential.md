---
title: opencode never holds an Anthropic credential
date: 2026-12-31
category: security
tags: [anthropic, opencode, credentials]
problem_type: knowledge
module: backend/remote-chat-agent
---

# opencode never holds an Anthropic credential

**opencode never holds an Anthropic credential of any kind** — no
`ANTHROPIC_API_KEY`, no `ANTHROPIC_AUTH_TOKEN`, no `apiKeyHelper` shim. Anthropic
models are reached **exclusively** through the `claude` CLI (no service of this repo
drives it any more), authenticated by a subscription credential
captured via `wf secret login claude` / the `vnc-auth-capture` flow above — never
by a per-token key on the opencode path. This is a standing constraint, not a
preference to re-weigh per change.

The deployed `backend/remote-chat-agent` is the Rust service `rca-service`
(`backend/remote-chat-agent/service`), and it serves opencode alone: it reaches the
opencode server over HTTP, never spawns it and never reads an Anthropic
credential, so the constraint holds by construction. The startup check
(`rs/src/startup.rs`) refuses to start, by name, when `AGENT_CLI` names a backend
it does not serve (`claude`, `codex`) or is not a backend at all. Neither gateway exists any more: the TypeScript ones
(`claudeGateway.ts`, `codexGateway.ts`) were removed with the rest of the Node
service, and no Rust gateway drives either CLI. The opencode runs of `wf rca ask`
and `wf rca plan` (which runs `wf rca ask` per unit) strip `ANTHROPIC_API_KEY` and
`ANTHROPIC_AUTH_TOKEN` from the `opencode` child's environment (black-box test
"wf rca ask and the Anthropic credential policy").
