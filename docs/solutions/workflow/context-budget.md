---
title: What an agent keeps in its context window
date: 2026-12-31
category: workflow
tags: [context, tokens, handoff]
problem_type: knowledge
module: workflow
---

# Context budget

**Token budget** (1M window — trigger compaction at 700K used):

| Category | Budget | Rule |
|---|---|---|
| System prompt + AGENTS.md | ~15K | Static — never grows |
| Tool definitions | ~10K | Static |
| Message history | ~400K | Compress old turns first |
| Tool outputs | ~200K | Mask after 3+ turns (see below) |
| Working files | ~75K | Evict after use |
| Reserve | 300K | Buffer for bursts |

**Observation masking** — after a Bash output has served its purpose (you've read it and acted on
it), replace it in your mental model with a compact reference. The PostToolUse hook saves outputs
>1.5KB to `.agents/tmp/bash-<id>.md` automatically and injects the path into context. On
subsequent turns, reference the file — don't re-include the full output.

Pattern: `[Obs saved to .agents/tmp/bash-abc123.md. Key: first 200 chars… Use Read with offset/limit.]`

**Scratch pad** — for any output you generate yourself that is too large for inline context:
write to `.agents/tmp/<topic>-<date>.md`, return a 1-line summary + path. Read back with line
ranges or grep. Never re-read the whole file.

**Context partitioning** — spawn parallel subagents when a task exceeds 60% of the window budget
or decomposes into ≥3 independent subtasks. Give each subagent only the context it needs — not the
full session history. Cross-agent handoffs go in `.context/attachments/<id>/` (see `.context/README.md`).

**Session handoff** — when context exceeds 70% or a session is ending for another agent to resume,
run `/handoff` to generate a structured summary in `.agents/tmp/handoff.md`. The next session
reads that file at start instead of re-deriving everything.
