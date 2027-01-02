---
title: "Scheduled tasks are clocks: a named tick into a persistent session, never a standalone prompt"
date: 2026-11-08
category: workflow
module: scheduled-tasks
problem_type: workflow_issue
component: development_workflow
severity: medium
applies_when:
  - "A recurring or one-off task is scheduled (create_trigger, a cron, a reminder)"
  - "An existing scheduled task is renamed, moved or deleted"
symptoms:
  - "A scheduled session starts without the repository and goes idle after seconds"
  - "The list of scheduled tasks mixes names and prompts of different shapes"
related_components:
  - docs/runbooks/test-report-routine.md
tags: [scheduled-tasks, clocks, claude-code, schedules-session]
---

# Scheduled tasks are clocks

A scheduled task is a **clock**: a named, thin task that fires a one-sentence tick into a persistent session which already has the repository. What to do on a tick lives in the repo (a runbook or the session's standing steps), never in the task's prompt. A standalone task that starts a fresh session has no repository (`config:no-git-repo`), cannot attach one reliably and went idle after seconds in two runs on 8 Nov 2026.

Since the move to the public `nuesslerm/mobile-learning-app` (decisions: `docs/audits/2026-11-11-scheduled-tasks-audit.md`) a clock exists only where judgement is needed. No GitHub workflow runs on a schedule (all removed 16 Dec).

## The clocks

Three Claude clocks, all created by the owner or a live session against this repository, never by a code change:

| Clock | Cron | Fires into | Standing steps |
| --- | --- | --- | --- |
| `Test report clock (every 6 h)` | `43 */6 * * *` | `session_01MdgrcfVk6KdjZ7thCpM7kp` | `docs/runbooks/test-report-routine.md` |
| `Library update check clock (weekly)` | `CRON_TZ=Europe/Berlin 17 6 * * 1` | `session_01MdgrcdJGE5MkZS29xApR9c` | `docs/runbooks/library-update-check.md`; to be created by the owner or a live session, prompt: `Scheduled tick: the weekly library update check is due. Do your standing steps for it (docs/runbooks/library-update-check.md; one-line reply).` |

The two persistent sessions (`schedules`, `reports`) were created on 12 Nov 2026 with this repository as their source; ids are in the table. They need push access to `dev` under the repository ruleset (unconfirmed until the first trial tick).

## The pattern

- **Name:** `<What> clock (<cadence>)`, for example `Test report clock (every 6 h)`.
- **Target:** `persistent_session_id` of the session that has the repository. `create_trigger` is the only call that sets the session: `update_trigger` cannot move a task, so a wrong target means create a new task and delete the old one.
- **Prompt:** `Scheduled tick: <what is due>. Do your standing steps for it (<runbook>; one-line reply).`
- **Cron:** `CRON_TZ=Europe/Berlin <m> <h> * * *` for a Berlin time of day, a minute that is not :00 or :30; hourly cadences use minute 0.
- **No connectors, no repository source, no model override.**

## Checklist for a new or changed task

1. Add the runbook or standing step in the repo first; the tick refers to it.
2. `create_trigger` with the name, the cron, the session id and the tick prompt.
3. Delete the old task if one is replaced; check `list_triggers` shows the new name in the pattern.
4. Say in the runbook which task fires it (`test-report-routine.md` does).
