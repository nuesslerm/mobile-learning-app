---
title: "Land on the dev trunk: the standing dev to main pull request, rebase and push rules"
date: 2026-11-08
category: workflow
module: git-workflow
problem_type: workflow_issue
component: development_workflow
severity: high
applies_when:
  - "Starting work, landing a change or the dev to main pull request was merged"
tags: [dev, main, push-gate]
---

# Land on dev

Moved verbatim from the always-on `CLAUDE.md` section "Land on dev" (8 Nov 2026), where a short rule now points here.

When the open `dev` → `main` PR is merged or closed, open a new `dev` → `main` PR at once, titled exactly `dev → main` with the body exactly ``This is `dev` `` (the PR is the trunk's standing target, not a feature branch: never put a changelog in it). Work autonomously: ask the owner as little as possible. Before any work, bring `dev` to parity with `main`: create `dev` from `origin/main` if missing, then merge `origin/main` into `dev` when it has commits `dev` lacks (procedure and the rebase hazard: `docs/solutions/workflow/dev-parity-with-main.md`). Fetch `origin/dev`, merge it into local `dev` when needed, run the lefthook suite, and push. Preserve the existing `dev` history. Deploy is automatic on push to `dev` -- CI ships only the services whose package graph changed; never call `/redeploy` by hand. Before any trunk-tied test tier, confirm the remote head equals the pushed commit (`docs/solutions/workflow/stale-checkout-mistaken-for-missing-code.md`). Use `dev` for ordinary trunk work. Never delete a branch, local or remote (spike, plan, dev or stale): stale branches are kept and ignored.

## When the owner asks for a clean PR or a fresh PR

For a **clean PR from dev to main** or a **fresh PR from dev to main**, use the shared `dev` branch as the PR head.

1. Fetch `origin/main` and `origin/dev`. Bring local `dev` up to date with the remote, preserving existing commits.
2. Merge `origin/main` into `dev`, resolve conflicts, and push `dev` normally. This preserves the shared history, including commits previously squash-merged into `main`.
3. Fetch again. Verify `git merge-base --is-ancestor origin/main origin/dev` succeeds and inspect `git diff origin/main...origin/dev`.
4. Open the standing PR with head `dev`, base `main`, title `dev → main` and body exactly ``This is `dev` ``. If that PR is already open, the push updates it. Return its link.

For **other clean or fresh PRs**, fetch `origin/main` and create a task branch from that commit. Carry over only the requested changes. Before opening the PR, fetch again and inspect both `git log --oneline origin/main..HEAD` and `git diff origin/main...HEAD`. Every commit and changed hunk must belong to the task.

## Batches, landed as they pass (22 Nov 2026, batch rule 22 Nov evening)

A restart of the sandbox (several on 22 Nov, probably memory pressure from builds in `/dev/shm`) wiped build outputs and any worktree under `/dev/shm`, and the agents that held a day of uncommitted work could not commit it quickly because the gate refuses code that does not build. The rule that follows:

- One commit per verified batch: every slice of one track or round that is green together (a feature's pieces, a plan's slices), then the gate once. The gate costs 5 to 10 minutes per commit on two shared cores, so a slice is never its own commit (owner's call, 22 Nov: waiting for the gate ten times in a row is the failure). One concern per batch still holds: unrelated changes are separate batches. The commit body lists one line per slice with its plan id, and the issue State lists them.
- Commit and push each batch the moment it is green and within an hour of starting it; the push does not wait for CI (see "Never wait on CI").
- A delegated or workflow agent is told the same in its brief: commit once per batch it was given (its whole track unless the brief splits it). The lead integrates a track as one commit: `git cherry-pick -n <first>^..<last>` or `git diff --binary <a> <b> | git apply --3way --index`, then one `git commit`; never one gate per slice.
- Work trees outside the main checkout live on disk (`/home/user/...`), not in `/dev/shm`.
- Build only the packages you changed; cargo is capped at 2 jobs in `~/.cargo/config.toml`.

## Protect dev history

A direct push suffices when local `dev` descends from the remote tip. If the remote advanced, fetch it and merge `origin/dev` before pushing. The repository's Lefthook pre-rebase hook rejects a rebase of `dev`, including when the branch is named explicitly from a different branch. Local setup configures pulls on `dev` to merge. Existing checkouts can install the hook with `pnpm exec lefthook install`. GitHub protects the remote branch from non-fast-forward pushes.

## When several sessions share one checkout

Two sessions that edit one checkout commit each other's half-done files, and the staged gate reads the unstaged ones too: it compiles the working tree, not the index. Work in your own tree instead (30 Dec 2026):

1. `git worktree add --detach ../<name> origin/dev`, then install there once (`pnpm install --frozen-lockfile`, which also points the hooks at it).
2. Commit on the detached head, `git merge origin/dev` when it moved, then `git push origin HEAD:dev`. No branch is created, so none has to be deleted.
3. Keep only the batch you are about to commit in the tree. Set a later batch aside as a commit, not as a stash: every worktree shares one stash list.
