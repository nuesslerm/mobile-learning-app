# Layer-scoped lint and test implementation plan

## Goal

Lint the layers that own changed code. Run unit suites for those layers and the code that consumes them. A Tamil Writing UI edit should leave domain and data suites out of the task list. A domain edit should run the domain suite and the suites that depend on domain behavior. Keep full-run coverage and the architecture rules that enforce those boundaries.

**Where it stands.** Pre-commit already uses the Git index and lints owning pnpm packages. Its typecheck and unit selection follows package dependents. The gap is inside a package and for standalone Nx projects. On dev at `a2cb14e1`, the full CI plan listed the app unit target but omitted the LeetCode and Tamil Writing unit targets. The app unit command excludes both feature trees.

**Order.** Restore feature coverage, prove the Tamil Writing pilot, then use the measured results to extend it and identify package splits. Each section closes with a hosted checkpoint on `dev`.

**Rules.** Keep the app and feature public imports stable during the pilot. Use the existing NX runner, cache, and Git inputs. Keep cross-layer import checks, manual full runs, and CI flow and E2E coverage. Benchmark the gate changes and record target counts, times, and cache behavior in the existing decision log. Track progress in the issue body.

## Decisions

1. 29 Nov 2026, owner direction. Split oversized packages along clean architecture boundaries and keep upper-layer edits from triggering lower-layer lint and unit suites.
2. 29 Nov 2026, proposed implementation. Use existing feature rings as the unit of selection for the pilot. Keep one Nx project for Tamil Writing and give it ring-scoped targets. Introduce a physical package when it has a coherent API and enforceable dependencies.
3. 29 Nov 2026, proposed implementation. Pre-commit compares the index with HEAD. CI compares its planned base with the candidate revision. Both use the same ownership and reverse-dependency rules. Lint follows ownership. Unit tests follow ownership and consumers. Typecheck may read imported code and follow consumer projects.

## G · Restore feature unit coverage

### G1. Schedule existing standalone feature targets

- [ ] **Local** · Prove selection with the staged-gate and CI planner tests.
- [ ] **CI** · Prove the feature suites execute on the checkpoint.
- **Do.** Update `clis/pipeline/src/test_plan.rs` (`package_tests`, `run_package_stage`) and `clis/pipeline/src/verify.rs` (`run_gate`) to recognize standalone Nx check targets. Read checked-in project metadata through one shared selector. Keep pnpm and Cargo discovery for their existing targets. Give the most specific project ownership of a path, and include consumers through declared dependencies. Preserve explicit selection of project-and-target pairs when batching Nx invocations.
- **Proof.** In `clis/pipeline/tests/flow/check.rs`, prove an in-app feature edit requests its own unit target and that an app-shell-only edit omits both feature suites. Run `wf ci plan tests --all --json` and verify that it contains exactly one unit entry each for `feature-leetcode` and `feature-tamil-writing`. Run their real targets and compare the test list with the feature tests excluded from the app unit command. Confirm the separate flow configuration still owns `*.flow.test.*`.
- **State.** Not started. The omission in the full plan is reproduced.

## T · Pilot layer-scoped checks in Tamil Writing

### T1. Give Tamil Writing ring-scoped targets and cache inputs

- [ ] **Local** · Run the affected check matrix and all Tamil Writing unit tests.
- [ ] **CI** · Prove the same selection and coverage in the hosted pipeline.
- **Do.** Extend `frontend/mla-tamagui/features/tamil-writing/project.json` with lint and unit targets scoped to its existing rings. Use Vitest's unit configuration and limit each suite to its owned test paths. Configure cache inputs from the same dependency direction as selection. Each suite hashes its own files, the rings and external inputs it reads, and shared configuration. Preserve feature-wide import-boundary validation and app checks for actual shell consumers. If the app lint currently scans the same feature files, scope the affected app lint to its own files while retaining the full lint path. Handle the barrel, shared config, deletions, and both sides of moves. For an unowned file inside the feature or a shared setup input, fall back to the feature-wide checks.
- **Proof.** Check the staged path and CI plan against this matrix. Inspect selected targets as well as cache outcomes. A skipped suite must be absent from the selected tasks even with a cold cache.

  | Change | Lint | Unit checks |
  | --- | --- | --- |
  | `ui/TamilCourseScreen.tsx` | UI | UI and actual consumers, including route coverage where present |
  | `data/lessons/curriculum.ts` | Data | Data and actual consumers through composition and routes |
  | `domain/lessons/course.ts` | Domain | Domain and dependent data, state, UI, and route coverage where present |
  | Feature barrel or a shared test configuration | Applicable feature-wide checks | Full feature coverage |
  | Code moved between rings | Both owning rings | Both owners and their consumers |

- **Proof of coverage.** Compare the union of all ring unit test lists with `pnpm exec nx run feature-tamil-writing:test:unit` before the change. Every test must appear exactly once in the ring union. Stage a prohibited inward-layer import of an outer layer in a disposable checkout and verify the architecture check rejects it. Compare one cold and one warm UI-only run with the baseline. Record duration and tasks executed, and verify that the domain suite's cache key is unchanged by the UI edit.
- **Needs.** G1.
- **State.** Not started. The pilot fits the existing layout.

```text
frontend/mla-tamagui/features/tamil-writing/
├── domain/       Pure rules and ports
├── data/         Adapters
├── state/        Hooks and stores
├── ui/           Screens and components
├── di/           Composition
├── routes/       Route entry points
├── testing/      Shared test support
├── index.ts      Feature entry point
└── project.json  Feature and ring-scoped Nx targets
```

## R · Extend the checks and split oversized packages

### R1. Extend to LeetCode and measure package boundaries

- [ ] **Local** · Prove LeetCode check direction and account for every unit test.
- [ ] **CI** · Prove changed and full plans through the hosted checkpoint.
- **Do.** Apply the verified selector to `frontend/mla-tamagui/features/leetcode/project.json`. Model editor and judge bundle inputs explicitly so freshness checks still run when their actual inputs change. Rank the large packages by production source, cold check time, and how often an edit triggers unrelated suites. Start with the app shell, coding-agent feature, and `clis/pipeline`. Use those measurements to pick independently testable capabilities with stable import boundaries.
- **Proof.** An isolated UI edit leaves the domain and judge suites unselected. An edit to a shared judge protocol schedules its actual consumers and bundle checks. Compare the full test inventory before and after, and record the ranking with the reason for each proposed split.
- **Needs.** T1.
- **State.** Not started.

### R2. Extract the first measured package boundary

- [ ] **Local** · Prove directional selection and preserved behavior after extraction.
- [ ] **CI** · Prove the changed and full plans through the hosted checkpoint.
- **Do.** Extract the highest-impact coherent capability from R1. Show the final folder tree with source and destination paths before a move. Keep domain code free of I/O, place ports with the code that consumes them, and wire adapters in the composition root. Update package manifests, exports, and the Nx or Cargo graph together. Give the extracted package its own lint and unit targets.
- **Proof.** Run strict layout and architecture checks, full coverage for the old and new package boundary, and compare affected plans for an edit on each side. Report before and after size and cold task counts. Use that evidence to select any further splits.
- **Needs.** R1.
- **State.** Not started.

## Blocked

None.

## Done

- Pre-commit lint selection uses staged owning packages as of `a2cb14e1`. The same change extracted repository architecture checks into `pipeline-architecture`.

## Parked

None.

## References

- [Staged gate and project ownership](https://github.com/nuesslerm/mobile-learning-app/blob/a2cb14e12e006664c53031c2a8b3eb449b4c7052/clis/pipeline/src/verify.rs#L302)
- [CI planner and package targets](https://github.com/nuesslerm/mobile-learning-app/blob/a2cb14e12e006664c53031c2a8b3eb449b4c7052/clis/pipeline/src/test_plan.rs#L102)
- [Tamil Writing Nx project](https://github.com/nuesslerm/mobile-learning-app/blob/a2cb14e12e006664c53031c2a8b3eb449b4c7052/frontend/mla-tamagui/features/tamil-writing/project.json)
- [Architecture boundaries](https://github.com/nuesslerm/mobile-learning-app/blob/a2cb14e12e006664c53031c2a8b3eb449b4c7052/docs/solutions/architecture/hexagonal-architecture-by-package-type.md)
