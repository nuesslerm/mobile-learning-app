---
title: "Track long-running work in one GitHub issue: its shape, how to add work, update it and complete it"
date: 2026-11-19
category: workflow
module: git-workflow
problem_type: workflow_issue
component: development_workflow
severity: medium
applies_when:
  - "Starting work that spans many items, sessions or commits, or being asked to drive an issue to completion"
  - "Adding an item, changing an item's status, closing a checkpoint or listing a blocker"
tags: [issue, plan, tracking, state, done, blocked]
---

# Track long-running work in one GitHub issue

Use [issue #108](https://github.com/nuesslerm/mobile-learning-app/issues/108) as the format for repository issues. The issue shows what is left, the current result or blocker, and what proves the next step. Use `##` headings for work areas and one task-list checkbox per independently verifiable outcome. Keep existing item IDs. For a small issue, one heading and a checklist are enough.

```markdown
## Desktop capture

- [x] **🟢 F1 · Discovery.** All three starting seeds passed. [Evidence](https://example.com/run)
- [ ] **📍 Currently here · F2 · Provider reconnect.** Stock Codex passed. Record the Claude variant and link its verified artifacts.
- [ ] **🔴 D8 · Simulator proxy.** Network setup needs Mac administrator authentication.
- [ ] **⚪ E1 · Phone readiness.** Waiting for D8 and desktop acceptance.
```

Use a single `📍 Currently here` label on the active bullet. If no item is being worked, leave the marker off. Use `🟢 Verified`, `🟡 In progress`, `🔴 Blocked`, and `⚪ Waiting` as needed, with words in the bullet that explain the state. Keep “what happened” and “what's next” together. Put dependencies, completion criteria, decisions that affect active work and genuine blockers in the visible checklist. Use links that resolve to the evidence or plan. Use at most one optional `<details>` section at the very bottom for historical context and links. Keep the issue free of overview tables, duplicate status sections, and per-attempt logs.

## Keep the body current

- Read the live issue body before starting and at each checkpoint. Apply scope and acceptance changes from the issue as written.
- Edit the body in place when the active item, blocker, or verified result changes. Move the current marker with the work. Replace outdated state and link the accepted evidence in the same bullet. Keep the item open until it meets its stated acceptance criteria.
- Add new work to its area with a checkbox, proof and any prerequisite. Attribute decisions that change active scope to their source and record their effect in the affected item. Put supporting detail in a linked plan.
- Honor the issue's own evidence requirements. Where local evidence is the acceptance gate, CI can provide supplemental comparison. Record a hosted gate on the exact revision where the issue calls for it.
- When work stops, record the last verified result and what remains. A blocker names what was tried and the smallest action that unblocks it. Mark the issue complete only when its required work has been verified.
- Edit the body only. Re-read it immediately before writing, preserve concurrent edits, then verify the saved body.

## Rules of Agentic Work

Every open issue starts with this section, above all other content. Keep it verbatim and re-add it if an edit drops it.

```markdown
## Rules of Agentic Work

- Follow `docs/solutions/workflow/work-tracking-issue.md`: checklist bullets with inline status, one `📍 Currently here` marker, re-read the body before editing it, edit the body only.
- Order the issue by order of work, top to bottom: sections first, and the todos inside each section.
- Use subagents whenever useful to speed up independent work in parallel.
- Work trunk-based on `dev`: no new sub workspaces or worktrees. Commit small and often so the trunk stays as clean as possible.
- Recording required for each milestone: a milestone is verified only once a recording of it working is linked in its bullet.
```
