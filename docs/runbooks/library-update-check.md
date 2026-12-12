---
title: library-update-check - the weekly check that libraries are versioned and consumers are current
verifies: wf lib outdated names every library with its manifest, latest release and lagging consumers, and wf check --library-versions is green; the scheduled session adopts the safe releases and records the rest
tier: runbook
---

# library-update-check

The instruction file of the scheduled task "Library update check clock (weekly)", which fires into the persistent `schedules` session. Policy: `docs/solutions/architecture/library-versioning.md`.

Standing steps on a tick:

1. `wf check --library-versions`. Red means a rule is broken; fix the finding (never add to `clis/pipeline/data/library-versions-known.json`), or if the list holds an entry that no longer occurs, remove it.
2. `wf lib outdated --json`. For each library with `pinnedBelowLatest` or a requirement with `matchesLatest: false`, raise the consumer's `version` and commit its `Cargo.lock` (a patch or minor release is safe when the consumer's tests pass; a major release is a finding for the owner). A `manifestMatchesLatest: false` is a release that was not finished: run `wf lib release` or restore the manifest.
3. Third-party dependencies are not covered by the verb: run `cargo outdated` in one library workspace per tick (round robin) and record anything a major behind in `docs/known-gaps.md`.
4. Reply in one line: libraries checked, consumers raised, findings left.
