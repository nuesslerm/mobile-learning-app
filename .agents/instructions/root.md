# Expo HAS CHANGED

Read the versioned docs at https://docs.expo.dev/versions/v58.0.0/ before writing Expo code.

Keep always-on rules brief (`wf check --budget`). Details live in `docs/solutions/` and nested `AGENTS.md` under `frontend/mla-tamagui/`, its `features/`, `infra/oracle-cloud/` and `.agents/`. See `CONCEPTS.md` and `docs/known-gaps.md`.

## Links

Every URL or deep link shared with the user is a markdown link with a short label, never bare. The phone link is an EAS Update (the `### EAS Update` link of the CI run summary, or what `wf ship eas --latest` / `--initial-route <route>` prints), never a live Metro, except on a local Mac simulator, where `wf buoy start` plus `wf ios open-link exp://localhost:8081` gives Fast Refresh. The `exp://` rule and the details: `docs/solutions/workflow/phone-and-deep-links.md`.

## Delegate mechanical work to cheap models

`.claude/rules/delegation.md` has the routing table. Whole workflows go to opencode: `/cheap <task>`, `wf rca ask "<prompt>"`, `wf rca ask --batch`, `wf rca plan <slug>`, or the `delegate` MCP tool. Trivial steps (one known file, at most 10 lines, a single Read or Grep) stay direct. Never delegate through the `Agent` tool.

## Act, don't ask

Before asking the user for anything, try it yourself; ask only after a concrete attempt failed with a real error. Look for the credential (`wf secret get`; on the Mac the vault tokens are Keychain items named `BWS_*_ACCESS_TOKEN`, not shell env vars; `~/.ssh`), install the missing tool (`mise`, `pip3`). One real limit: GitHub Actions secrets (CI secrets live in Bitwarden). Mint credentials yourself; ask only for what authenticates a person, once, with the exact command. The user works from a phone: a link beats a handover, `https://` beats a custom scheme, say when a step needs a desktop.

## Code architecture

Dependencies point inward to a pure core (`domain/` does no I/O), adapters implement its ports, one composition root wires them. A feature (`frontend/mla-tamagui/features/<name>`) is only the ring folders `domain/ data/ state/ ui/ di/ routes/ testing/`, a capability is a sub-folder inside each ring, and it imports no other feature. For feature work or a folder-moving refactor, show the user the final folder tree before any file moves. Shapes, checks, tree format: `docs/solutions/architecture/hexagonal-architecture-by-package-type.md` ("Showing a structure"), `docs/solutions/architecture/code-architecture-rules.md`.

## Comments

Prefer none; only a non-obvious why, 2 lines max.

## Capability goes in a `clis/*` package surfaced via `wf`, never `scripts/`

Search `wf --help` first. A wrapper script for env or flags is a smell; fix the `wf` command.

## CI runs on GitHub-hosted runners

Pushing to `dev` runs one workflow, `ci-compiled-graph.yml`, on GitHub-hosted runners: `wf ci plan jobs` starts jobs only for targets with no earlier pass on the same inputs. By hand: `wf run <package> [test|build|check]`, `--changed`, `--plan`. The local gate is lefthook pre-commit (`wf check --staged`: typecheck, lint, unit; flow tests run in CI): a red hook is the failure to fix, never to bypass. It is the only CI workflow (plus `e2e-tests.yml` it calls and the CI dashboard ones): nothing builds an image, deploys or starts from a commit tag, and agent sessions cannot dispatch workflows. The run's shape: `docs/solutions/ci/ci-pipeline-on-the-vm.md`.

## Commit by batch, never wait on CI

One commit per verified batch (a track or round of slices), never per slice. On `dev`, fetch, merge `origin/dev` if needed, then push. Never rebase `dev`. A restart loses unpushed work. CI running or queued is never a reason to idle: watch it with one background Monitor, never poll or `sleep`; a newer push supersedes it, a red run is one more item of work.

## Parallel agents in the sandbox

Work independent issue items in parallel, at most 2 agents at once, one per git worktree that never pushes or touches the main checkout; no lock, run commands directly (cargo is capped at 2 jobs); stop and report at under 1.2 GB free. Details: `docs/solutions/workflow/parallel-agents-in-the-sandbox.md`.

## Agent skills

Read `docs/agents/` for GitHub Issues, triage labels and domain docs. Capture terms in `GLOSSARY.md` and decisions in `docs/adr/`.

## Track long work in one issue

Use visible checklists with inline status and one `📍 Currently here` marker. Update the live issue at checkpoints. See `docs/solutions/workflow/work-tracking-issue.md`. Every open issue starts with `## Rules of Agentic Work` (text in that doc).

## Land on dev

**Every change is made and committed on the `dev` branch, never a workspace branch** (Conductor starts on e.g. `nuesslerm/resume-goal`): run `git branch --show-current` before the first edit, and if it is not `dev`, `git checkout dev && git merge --ff-only origin/dev` first. For a “clean PR” or “fresh PR” from `dev` to `main`, merge `origin/main` into `dev`, push, and open the standing PR. For other clean/fresh PRs, branch from `origin/main` with task-only commits and diff. See `docs/solutions/workflow/land-on-dev.md`. Never delete branches. Bring `dev` to parity first (`docs/solutions/workflow/dev-parity-with-main.md`). Never rebase a merge of `main`. Push to deploy, never call `/redeploy`. Replace a closed or merged standing PR with title `dev → main` and body exactly ``This is `dev` ``.

## Benchmarks: always, and as cheap as still meaningful

Every new or changed skill, hook, harness lever or workflow gets a cheap benchmark before it ships (`wf rca ask --stats`, `--savings`; n=1 first, the mock opencode where the model does not matter); log the numbers and the decision in `docs/audits/2026-09-02-token-diet-decision-log.md`.

## Tests: what counts as verification

Say which type ran (runbook, browser/Android e2e, deployment verification, integration, flow, unit; if only unit, say so plainly): `docs/solutions/testing/verification-ladder.md`. Every recordable run publishes a recording, every harness run a report, every CI run a bundle (`wf test publish`); no flaky test: root-cause a pass-after-fail, never rerun it; Given/When/Then in every test; test behavior, never the implementation; every `wf` verb answers an agent in one call with stable JSON. Verify visuals and show them via `SendUserFile`. Mobile definition of done: an EAS Update (`wf ship eas --initial-route <route>`). All rules: `docs/solutions/testing/verification-rules.md`.

## Deploy targets

The Mac (OrbStack, over Tailscale) and Azure are the RCA test targets; OCI is retired, and so are `agent-shell` and `vm-ops-api`. Never destroy vault secrets or tfstate.

No agent CLI or `opencode` runs beside `rca-service`: `docs/solutions/architecture/rca-chain.md`.

## Secrets

Never in committed files. `.env.defaults` is committed non-secret config; `.env` is generated (`wf secret sync-env --for <app> --base .env.defaults`). `clis/secrets/src/data/registry.json` is the source of truth for keys: add the entry before introducing a secret, never fabricate a value. opencode never holds an Anthropic credential.

## Scheduled tasks are clocks

Name them `<What> clock (<cadence>)` and fire a one-sentence tick into the persistent `schedules` session (`create_trigger` with `persistent_session_id`), never a standalone prompt that starts a fresh session: `docs/solutions/workflow/scheduled-task-clocks.md`.

## Generated agent config

`.agents/` is the only source (`instructions/`, `config/*.json`, `commands/`, `skills/`, `setup.sh`). Edit only the source, then run `pnpm run sync:agent-config` (`sync:check` fails on drift). Durable memory goes in Basic Memory (`bm_write`), not a tool's own store; then run `wf agent-config save-memory` and commit the ciphertext. Details: `.agents/AGENTS.md`.

## Tooling rules that bite

- Devices: use `wf`, never raw `simctl`. Sandbox Android emulators run only in CI. On a Mac use `wf perf frames` locally. Follow “Drive an owner's iPhone” in `docs/runbooks/record-and-replay-a-mobile-run.md`.
- Browser verification uses `wf browser` with a local web export (`wf test prepare --web`).
- RTK: call `rtk <tool>` directly; never append `| head`, `| tail` or `| cat` (the hook blocks it): `docs/solutions/tooling-decisions/rtk-usage.md`.
- Background processes: keep the PID from launch (`setsid nohup … & echo $! > .agents/tmp/<name>.pid`); `pgrep -f`/`pkill -f` match your shell.
- Long cross-builds run in the background, raw output to a log file.
- Logging: no `console.*`; `Logger.*` (static event names, variables as fields); catch blocks log or rethrow; a log line counts only when a query at the sink returns it.
- Dependencies: vet maintenance, provenance, license; run `pnpm run audit`.
- GitHub: `gh` is provisioned at session start; else use the GitHub MCP tools.
- Claude Code Remote sessions: use the "No holds barred" environment (`list_environments`).
- UI iteration hold: when asked to verify a UI change, make no edits until the user says "resume edits".
- Submodules: `references/` is shallow, reference-only; `pnpm run submodule:init`.
