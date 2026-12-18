# Nightly audit log

One entry per night, appended by the nightly audit session (the "Nightly audit clock (daily)" tick into `session_01MdgrcdJGE5MkZS29xApR9c`, in `nuesslerm/mobile-learning-app`) (procedure: `docs/runbooks/nightly-audit.md`; before 7 Nov 2026 "ci nightly cost review"). Each entry: the date, the numbers judged, the fixes landed (commit and the number each should move), the earlier fixes checked (measured number, kept or reverted) and what needs the owner (also recorded in the findings inbox issue, `#79`, once the owner session creates it).

## 2026-11-06 (set up by hand)

- The per-push `budget` job stopped failing on cost (`enforce: false`): the last runs measured 3601 CPU-seconds (run 42286286271) and 1889 (run 42293798628, after the pnpm single-saver rule, with two jobs still on the old `wf`), against a limit of 1000.
- Fixes already landed that the first nights must check: `e0474576` (browser e2e hash on the pinned Playwright: browser e2e 26 s and Android e2e 20 s replayed on run 42293798628) and `59a61f33` (only `flow-tests` packs the pnpm store: 3 minutes per other job saved).
- Open work: issues #359 and #360 of the former private repository.

## 2026-11-14

- Verdict: run 43404231153 (scheduled 2026-11-13 09:47 UTC, about 19 h old), `ok: false`, 299 findings, 90 hard. Largest: `should-have-hit` on `crate-t3-serve:cargo-integration` (484 s, 419 s), `crate-pipeline:cargo-contract` (395 s), `crate-deploy:cargo-flow` (339 s), `crate-orca-serve:cargo-integration` (304 s): the Nx cache held a result and did not serve it.
- Fixes landed: none. Cause of the cargo cache misses not yet read from the ledger; `wf ci audit` could not run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.6, latest 0.1.9 (drifted); orca check failed with 403 from api.github.com (no `GITHUB_TOKEN`); run 43403225970 failed in the record legs `record orca-scenarios` and `record orca-recorded`. Nothing landed.

## 2026-11-15

- Verdict: run 43579208549 (scheduled 2026-11-14 09:09 UTC, about 19 h old), `ok: false`, 490 findings, 132 hard: 64 `should-have-hit`, 59 `rejected-write`, 9 `seeded-lost`, 358 `replayed-nothing`. Largest waste: `crate-deploy:cargo-flow` (345 s, 211 s), `crate-t3-serve:cargo-flow` (116 s), `@backend/reporting-service:test:flow` (100 s). Worse than 2026-11-14 (299 findings, 90 hard): the cache misses and rejected writes persist.
- Fixes landed: none. The cause of the cache misses and rejected writes is not yet traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 now pinned 0.1.9, latest 0.1.9 (current). Newest track-contracts run 43651197829 (2026-11-14 23:02 UTC) failed in the drift report step; the run before it, 43647841263, passed. Orca not checked (no `GITHUB_TOKEN`).
- Inbox issue `#79` not updated: `gh issue view` is blocked in this session (GraphQL); the cache findings need a traced cause first.

## 2026-11-16

- Verdict: run 43700244708 (scheduled 2026-11-15 09:38 UTC, about 19 h old), `ok: false`, 281 findings, 67 hard (all `should-have-hit`), 214 `replayed-nothing`. Better than 2026-11-15 (490 findings, 132 hard): `rejected-write` (59) and `seeded-lost` (9) are gone. Largest waste: `crate-pipeline:cargo-contract` (478 s), `crate-deploy:cargo-flow` (258 s, 239 s).
- Fixes landed: none. The cause of the remaining `should-have-hit` misses on the cargo stages is not yet traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials). The audit run 43708903254 (2026-11-15 11:26 UTC) failed.
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.9 (current). The last two track-contracts runs failed: 43699839667 (2026-11-15 09:33 UTC, step "Check the pins") and 43651197829. Orca not checked (no `GITHUB_TOKEN`). Nothing landed.
- Inbox issue `#79` not updated: `gh issue` is blocked in this session (GraphQL).

## 2026-11-17

- Verdict: run 43844387127 (scheduled 2026-11-16 09:57 UTC, about 19 h old), `ok: false`, 422 findings, 62 hard (all `should-have-hit`), 360 `replayed-nothing`. Hard findings are flat against 2026-11-16 (67); total findings rose from 281. Largest waste: `crate-t3-serve:cargo-integration` (500 s), `crate-pipeline:cargo-contract` (364 s, 363 s).
- Fixes landed: none. The cause of the `should-have-hit` misses on the cargo stages is still not traced and now spans four nights; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 is behind: pinned 0.1.9, latest 0.1.10 (drifted). The last three track-contracts runs all failed in the step "Check the pins" (43843558576 on 2026-11-16 09:51 UTC, 43699839667, 43651197829), so no record or drift report exists for 0.1.10. Orca not checked (no `GITHUB_TOKEN`). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session): the audit cache misses (four nights) and the failing "Check the pins" step (three runs) need an owner or a session with the vault.

## 2026-11-18

- Verdict: run 44068892681 (scheduled 2026-11-17 10:52 UTC, about 18 h old), `ok: false`, 258 findings, 35 hard (all `should-have-hit`), 223 `replayed-nothing`. Hard findings fell from 62 (2026-11-17), and total findings from 422. Largest waste moved to the offload crate: `crate-offload:cargo-e2e-parity_features` (818 s), `crate-offload:cargo-e2e-parity_capabilities` (703 s), `crate-offload:cargo-e2e-parity` (376 s).
- Fixes landed: none. The cause of the `should-have-hit` misses on the cargo stages is still not traced (five nights); `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 still behind: pinned 0.1.9, latest 0.1.10 (drifted). The verb is now `wf mimic track` (`wf parity` no longer exists). The last four track-contracts runs failed in the step "Check the pins" (44068213532 on 2026-11-17 10:48 UTC, 43843558576, 43699839667, 43651197829), so no record or drift report exists for 0.1.10. Orca not checked (no `GITHUB_TOKEN`). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session). Owner items: the failing "Check the pins" step (four runs) and the cache misses.
- Update for the runbooks: `docs/runbooks/contract-tracker.md` still names `wf parity track`.

## 2026-11-19

- Verdict: run 44285179992 (scheduled 2026-11-18 10:24 UTC, about 18 h old), `ok: false`, 337 findings, 75 hard (all `should-have-hit`), 262 `replayed-nothing`. Up from 35 hard on 2026-11-18 (258 findings), in line with the 62 to 75 band of the earlier nights. Largest waste: `crate-pipeline:cargo-contract` (521 s), `crate-deploy:cargo-flow` (375 s, 253 s).
- Fixes landed: none. The cause of the `should-have-hit` misses on the cargo stages is still not traced (six nights); `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 still behind: pinned 0.1.9, latest 0.1.10. Cause of the failing "Check the pins" step found from the log of run 44283880083: `error: no matching package named rca-core found` (exit 101). `rca-core` is a dependency from the registry `mla` (`backend/remote-chat-agent/host/Cargo.toml`, `service-core/Cargo.toml`), and the hosted runner of `track-contracts.yml` has no way to resolve it. Same failure in the runs of 2026-11-16, 2026-11-17 and 2026-11-18. Not fixed here: it needs the registry configuration and its credential in the workflow (a secret, owner item), or building `wf` with the path dependency. Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session). Owner items: the `mla` registry access of the track-contracts runner; the cache misses.

## 2026-11-20

- Verdict: run 44506536687 (scheduled 2026-11-19 10:31 UTC, about 18 h old), `ok: false`, 305 findings, 0 hard (down from 75 on 2026-11-19): every finding is `replayed-nothing` (browser-e2e-tests, flow-tests shards and others, 0 s of waste each). The `should-have-hit` cache misses on the cargo stages are gone; no fix of this session did that, so the cause is unknown (a change on `dev` or the cache generation, not traced).
- Fixes landed: none. `wf ci audit` cannot run here (no `bws`, no ledger credentials). Next night: confirm 0 hard findings holds before closing the cache-miss item.
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 still behind: pinned 0.1.9, latest 0.1.10. Run 44505935412 (2026-11-19 10:28 UTC) failed in "Check the pins" again with `no matching package named rca-core found`: the runner of `track-contracts.yml` cannot resolve the `mla` registry (owner item, see 2026-11-19). Fifth failing run in a row. Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-21

- Verdict: run 44717396742 (scheduled 2026-11-20 10:13 UTC, about 18 h old), `ok: false`, 392 findings, 76 hard (all `should-have-hit`), 316 `replayed-nothing`. The 0 hard findings of 2026-11-20 did not hold: the cache misses are back at the 62 to 76 level. Largest waste: `crate-deploy:cargo-flow` (358 s, 301 s), `@app/remote-chat-agent:test:flow` (198 s). The one clean night is a data point for the cause (a change or a cache generation that night), not traced.
- Fixes landed: none. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.11 (two releases behind now). Run 44716575119 (2026-11-20 10:07 UTC) failed in "Check the pins" with `no matching package named rca-core found` again: sixth failing run in a row, the `mla` registry is unreachable from the runner (owner item, see 2026-11-19). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-22

- The tick fired at 04:41 UTC and reached this session at 11:02 UTC (6 h 21 min late); there was no entry for 2026-11-21 night's own verdict (run 44892121839 of 2026-11-21 09:59 UTC was not read).
- Verdict: run 45010088484 (scheduled 2026-11-22 09:58 UTC, about 1 h old), `ok: false`, 729 findings, 421 hard: 415 `should-have-hit`, 6 `group-overlap`, 26 `cancelled-while-running`, 282 `replayed-nothing`. Much worse than 2026-11-21 (392 findings, 76 hard); two new kinds, `group-overlap` and `cancelled-while-running`. Largest waste: `crate-t3-serve:replay-t3-core-core` (about 550 s each, repeated across runs), a stage not in the earlier top lists. The audit job itself ran 1 h 3 min (earlier nights 13 to 25 min), so many runs landed on `dev` in the window (cancellations and overlaps follow from newer pushes superseding runs).
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced (seven nights, one clean); `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.11. Run 45009674736 (2026-11-22 09:52 UTC) failed in "Check the pins" with `no matching package named rca-core found`: eighth failing run in a row, the `mla` registry is unreachable from the runner (owner item, see 2026-11-19). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-23

- Verdict: run 45019672027 (scheduled 2026-11-22 11:55 UTC, about 17 h old, the workflow run itself ended `failure` after 49 min but wrote the artifact), `ok: false`, 759 findings, 419 hard: 413 `should-have-hit`, 6 `group-overlap`, 27 `cancelled-while-running`, 28 `key-drift` (new kind), 285 `replayed-nothing`. Same picture as 2026-11-22 (729 findings, 421 hard); the largest waste is still `crate-t3-serve:replay-t3-core-core` (about 550 s each).
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; `key-drift` points at a cache key that moves between runs, which fits a cache input that changes per run (first thing to read when `wf ci audit` or the ledger is reachable). `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.11. No new track-contracts run since 45009674736 (2026-11-22 09:52 UTC, failed on `no matching package named rca-core found`, the unreachable `mla` registry; owner item, see 2026-11-19). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-24

- Verdict: run 45160669010 (scheduled 2026-11-23 10:56 UTC, about 18 h old), `ok: false`, 736 findings, 392 hard: 377 `should-have-hit`, 15 `group-overlap`, 44 `cancelled-while-running`, 300 `replayed-nothing`. Same level as 2026-11-23 (759 findings, 419 hard); `key-drift` (28 the night before) is gone. Largest waste: `mla-tamagui:test:flow` (627 s, 597 s) and `crate-t3-serve:replay-t3-core-core` (558 s). The audit job ran 1 h 21 min.
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced (nine nights, one clean); `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.11. Run 45160014078 (2026-11-23 10:52 UTC) failed in "Check the pins" with `no matching package named rca-core found`: ninth failing run in a row, the `mla` registry is unreachable from the runner (owner item, see 2026-11-19). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-25

- Verdict: run 45396275713 (scheduled 2026-11-24 12:43 UTC, about 16 h old), `ok: false`, 240 findings, 18 hard (all `should-have-hit`), 222 `replayed-nothing`. Down from 392 hard on 2026-11-24 and the lowest since the clean night of 2026-11-20. `group-overlap` and `cancelled-while-running` are gone (fewer superseded runs in the window; the audit job ran 29 min). Largest waste: `crate-orca-serve:cargo-integration` (123 s, 121 s), `crate-orca-serve:cargo-flow` (105 s).
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.11. Run 45395025359 (2026-11-24 12:35 UTC) failed in "Check the pins" with a different cause: the `rca-core` registry error is gone (the runner now builds `wf`, joins the tailnet and runs the plan), and the step ends at the "The marker was refused" branch (exit 1) of the plan. Cause of the refusal not read from the plan output (it is in the step's JSON, not in the failed-log lines). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-27 (covers the ticks of 2026-11-26 and 2026-11-27)

- The tick of 2026-11-26 04:41 UTC was queued and delivered only together with the tick of 2026-11-27 (both arrived at 2026-11-27 04:42 UTC), so no entry was written on 2026-11-26. This entry reads the last two verdicts.
- Verdicts: run 45605004655 (2026-11-25 11:30 UTC), `ok: false`, 530 findings, 46 hard (all `should-have-hit`), 484 `replayed-nothing`; run 45808306989 (2026-11-26 11:11 UTC, about 17 h old), `ok: false`, 756 findings, 113 hard (all `should-have-hit`), 643 `replayed-nothing`. Up from 18 hard on 2026-11-25 (240 findings) and growing two nights in a row. Largest waste both nights: `crate-t3-serve:replay-t3-core-core` (498 s; 564 s and 548 s), then `replay-t3-core-pull_requests` (167 s). Both audit jobs ran about 70 min.
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; the recurring stage is `crate-t3-serve:replay-t3-core-core`. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: t3 pinned 0.1.9, latest 0.1.13 (four releases behind). The last track-contracts runs 45806423876 (2026-11-26), 45604322745 (2026-11-25) and 45395025359 (2026-11-24) all failed in "Check the pins" after about 3 min (the registry error is gone, see 2026-11-25; the cause past that point is not read). Nothing landed.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-28

- Verdict: run 45987266598 (scheduled 2026-11-27 11:03 UTC, about 17 h old), `ok: false`, 610 findings, 49 hard (all `should-have-hit`), 561 `replayed-nothing`. Down from 113 hard on 2026-11-26. Largest waste: `crate-orca-serve:cargo-integration` (117 s, 105 s), `crate-t3-serve:cargo-flow` (108 s); the 500 s `crate-t3-serve:replay-t3-core-core` item is gone. The audit job ran 39 min.
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker, cause found: run 45986472504 (2026-11-27 10:57 UTC) failed at the step "Compare each pin with the newest release" because the plan refused the default marker: `11 sets named: at most 8 per commit, so one trigger cannot hold the runner for a day`. Locally `wf mimic track plan` on `[track t3]` is `ok` with exactly 8 sets (t3 pinned 0.1.9, latest 0.1.13); so orca adds 3 sets and the default `[track t3 orca]` of `track-contracts.yml` exceeds the cap whenever both apps are behind. This is why every scheduled run since 2026-11-16 failed (the earlier `rca-core` registry error is fixed). Fix to decide: split the scheduled default into one marker per app, or raise the cap. Owner item for the workflow change; this session pushes the marker per app by hand (runbook, step 1): `[track t3]` now, `[track orca]` in a later tick. Orca drift could not be checked here (api.github.com answers 403 without `GITHUB_TOKEN`).
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-29

- Verdict: run 46136258585 (scheduled 2026-11-28 10:40 UTC, about 18 h old), `ok: false`, 545 findings, 180 hard: 133 `should-have-hit`, 45 `rejected-write` (back after being absent since 2026-11-16), 6 `cancelled-while-running`, 2 `group-overlap`, 359 `replayed-nothing`. Up from 49 hard on 2026-11-28. Largest waste: `crate-pipeline:cargo-contract-nx_cache` (539 s), `crate-t3-serve:replay-t3-core-core` (531 s, 526 s).
- Fixes landed: none. The cause of the `should-have-hit` misses and the `rejected-write` is still not traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: the marker commit `[track t3]` (c11de23b) was the only action of the previous night; see the tracker line.
- Tracker: the `[track t3]` marker worked past the plan (8 sets, within the cap): run 46109435568 (2026-11-28 04:51 UTC, `workflow_dispatch` on `dev`) ran 34 min; 5 record legs passed (agent-cues, agent-methods, agent-queries, agent-turns, scenarios) and 3 failed within a minute: `t3-v0.1.9-recorded-1`, `-2`, `-3` with `ENOENT: no such file or directory, open 'clis/*/cassettes/t3-recorded*/corpus.json'`, a glob read as a literal path by the record leg of the `recorded` sets. Fix needed in the record leg or the set definition (not done here; code outside the audit scope). Scheduled run 46135818896 (2026-11-28 10:34 UTC) failed again at the plan with the 8-set cap (default `[track t3 orca]`, see 2026-11-28). t3 pinned 0.1.9, latest 0.1.13; orca not pushed (api.github.com answers 403 here and orca legs failed on 2026-11-13). Nothing landed.
- Owner items: the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-11-30 (tick delivered 19 h late; covers the verdicts of 2026-11-29 and 2026-11-30)

- The tick of 2026-11-30 04:41 UTC reached this session at 23:36 UTC (18 h 55 min late); no tick came on 2026-11-29 (the 2026-11-29 entry above was written for the tick of that date's morning, so this is the third late delivery).
- Verdicts: run 46262539938 (2026-11-29 12:29 UTC), `ok: false`, 479 findings, 174 hard (174 `should-have-hit`) plus 63 `key-drift` (the largest by waste: `e2e-skin-gallery:e2e-browser` 911 s and 892 s), 239 `replayed-nothing`, 3 `cancelled-while-running`; run 46413939040 (2026-11-30 11:56 UTC), `ok: false`, 533 findings, 258 hard: 245 `should-have-hit`, 6 `degraded` (new kind), 7 `group-overlap`, 271 `replayed-nothing`, 4 `cancelled-while-running`. Up from 180 hard on 2026-11-29. Largest waste: `e2e-skin-gallery:e2e-browser` (812 s, a new job from the skin work on `dev`), then `crate-t3-serve:replay-t3-core-core` (595 s). Both audit jobs ran 80 to 105 min.
- Fixes landed: none. A new, repeated item is the `e2e-skin-gallery:e2e-browser` job (key-drift on 2026-11-29, should-have-hit on 2026-11-30): its cache key moves between runs; that is a candidate for the first fix once `wf ci audit` or the ledger is reachable (`wf ci audit` cannot run here: no `bws`, no ledger credentials). The cause of the cargo-stage misses is still not traced.
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: no change. t3 pinned 0.1.9, latest 0.1.13. Scheduled runs 46253032676 (2026-11-29) and 46412441369 (2026-11-30) failed again after about 3 min (the 8-set cap of the default `[track t3 orca]`, see 2026-11-28); the `corpus.json` glob bug of the `recorded` legs (see 2026-11-29) is unchanged. No marker pushed this tick (a second `[track t3]` would hit the same three failing legs). Nothing landed.
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg; `bws`/vault credentials for this session, which would unblock `wf ci audit` and `wf vm stock` (the Hetzner stock clock has not run since 2026-11-24).
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-02

- No tick reached this session on 2026-12-01 morning's verdict window beyond the "nothing new" pass (no log entry then: the newest verdict was run 46413939040, already logged on 2026-11-30).
- Verdict: run 46728508791 (scheduled 2026-12-01 19:37 UTC, about 9 h old), `ok: false`, 399 findings, 212 hard: 201 `should-have-hit`, 10 `group-overlap`, 3 `cancelled-while-running`, 1 `degraded`, 184 `replayed-nothing`. Hard findings down from 258 (2026-11-30), but the top of the list is now one job: `e2e-skin-gallery:e2e-browser` with 1062 s, 1055 s and 908 s of waste (it was 812 s on 2026-11-30 and a `key-drift` item on 2026-11-29): the job re-runs although the cache held its result, three nights in a row. The audit job ran 1 h 44 min.
- Fixes landed: none. First candidate fix when the ledger is reachable: the cache inputs of `e2e-skin-gallery:e2e-browser` (a key that moves between runs). `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: no change. t3 pinned 0.1.9, latest 0.1.13; the scheduled run 46726812301 (2026-12-01 19:29 UTC) failed again after 4.5 min (the 8-set cap of the default `[track t3 orca]`, see 2026-11-28). Nothing landed.
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-04 (two ticks delivered together: 2026-12-03 and 2026-12-04)

- No entry was written for 2026-12-03: its tick arrived together with the one of 2026-12-04 at 04:42 UTC. Branch checked first (`dev`, per the new rule of `CLAUDE.md`).
- Verdict: run 47005927149 (scheduled 2026-12-03 00:45 UTC, about 28 h old, the newest finished one; the run of 2026-12-04 03:23 UTC, 47258769555, was still in progress, so there is no fresh verdict), `ok: false`, 627 findings, 321 hard: 311 `should-have-hit`, 7 `group-overlap`, 7 `cancelled-while-running`, 3 `degraded`, 299 `replayed-nothing`. Up from 212 hard on 2026-12-02. Largest waste: `crate-rca:cargo-e2e-compare_capabilities` (1451 s) and `crate-rca:cargo-e2e-compare_features` (1137 s), then `e2e-skin-gallery:e2e-browser` (1071 s, its fourth night in the top). The audit job runs 80 min.
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; the e2e-skin-gallery cache key and the new `crate-rca` e2e compare stages are the biggest items. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.13; run 47258077516 (2026-12-04 03:17 UTC) again refused the default marker: `11 sets named: at most 8 per commit` (the build of `wf` with `rca-core` from registry `mla` works now). Fourth week of the same failure.
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-05

- Branch `dev`; synced with `git merge --ff-only origin/dev` (the new rule of `CLAUDE.md`: never rebase `dev`).
- Verdict: run 47258769555 (scheduled 2026-12-04 03:23 UTC, about 25 h old, the newest finished one; no run since), `ok: false`, 469 findings, 281 hard: 255 `should-have-hit`, 25 `group-overlap`, 8 `cancelled-while-running`, 1 `degraded`, 180 `replayed-nothing`. Down from 321 hard (run 47005927149). Largest waste: `e2e-skin-gallery:e2e-browser` (911 s, 827 s; fifth night in the top) and `mla-tamagui:test:flow` (605 s). The `crate-rca:cargo-e2e-compare_*` stages of the previous night are not in the top this time.
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.13; the newest run 47258077516 (2026-12-04 03:17 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-06

- Verdict: run 47511946961 (scheduled 2026-12-05 10:57 UTC, about 18 h old), `ok: false`, 412 findings, 112 hard: 86 `should-have-hit`, 2 `rejected-write`, 20 `degraded`, 4 `group-overlap`, 3 `cancelled-while-running`, 297 `replayed-nothing`. Down from 281 hard (2026-12-05) and the lowest since 2026-11-28 (49). `e2e-skin-gallery:e2e-browser` is gone from the top; the largest waste is back on `crate-t3-serve:replay-t3-core-core` (696 s, 539 s) and `crate-t3-serve:cargo-integration` (363 s).
- Fixes landed: none. The cause of the `should-have-hit` misses is still not traced; `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.14; the newest run 47511499700 (2026-12-05 10:51 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-07

- Verdict: run 47649830569 (scheduled 2026-12-06 12:32 UTC, about 16 h old), `ok: false`, 1 finding, 0 hard (`replayed-nothing` on `core-tests (2/6)`). A Sunday with almost no runs on `dev` in the 24 h window, so the verdict says little; the number of judged runs, not the cache, explains the drop from 112 hard on 2026-12-06. The earlier scheduled run 47639483977 (2026-12-06 10:37 UTC) took 3 min.
- Fixes landed: none. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.14; the newest run 47638778628 (2026-12-06 10:30 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-08

- Verdict: run 47813907811 (scheduled 2026-12-07 11:49 UTC, about 17 h old, the job ran 2 min), `ok: false`, 1 finding, 0 hard (`replayed-nothing` on `core-tests (2/6)`), the same one-line verdict as the night before. Two quiet nights after the 112 to 321 hard findings of 2026-12-03 to 2026-12-06. Checked that the audit reads the right workflows (`clis/pipeline/src/infrastructure/ci_audit.rs` lists the six `ci-hosted-*` files that exist in `.github/workflows`); so the empty verdict means few judged runs in the window (the latest `dev` runs include a failing `mobile_core+lint+pre-release-testing`, and a failed job makes the timings not comparable), not a wrong filter.
- Fixes landed: none. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.15 (six releases behind); the newest run 47812746446 (2026-12-07 11:42 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-09

- Verdict: run 48070601347 (scheduled 2026-12-08 13:28 UTC, about 15 h old), `ok: false`, 154 findings, 0 hard (all `replayed-nothing`: integration-tests, core-tests shards, others). The first night with 0 hard findings over a real number of judged runs (154 findings, 45 min job) since 2026-11-20; the `should-have-hit` misses on the cargo and e2e stages did not show. No fix of this session did that; the cause is not traced (a change on `dev`, or a cache generation). Next night: confirm it holds before treating the cache-miss item as closed.
- Fixes landed: none. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.15; the newest run 48069487247 (2026-12-08 13:22 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-10

- Verdict: run 48332713516 (scheduled 2026-12-09 15:09 UTC, about 13 h old), `ok: false`, 255 findings, 110 hard: 90 `should-have-hit`, 20 `group-overlap`, 2 `cancelled-while-running`, 143 `replayed-nothing`. The clean night of 2026-12-09 (0 hard) did not hold: it was one night with few overlapping runs. Largest waste: `e2e-skin-gallery:e2e-browser` (1084 s, 826 s; sixth night in the top 3) and `crate-t3-serve:replay-t3-core-core` (688 s).
- Reading the findings of `e2e-skin-gallery:e2e-browser`: each says the job ran (13 to 18 min) in `browser-e2e-tests (1/2)` "although run 48277995238 (and 48277799854) already produced its result for the same inputs". The inputs in the project graph are fixed files (`e2e/skin-gallery.lua`, the browser goldens, a list of `clis/harness-core/src` files), so a moving key is unlikely; the pattern fits runs that overlap in time (20 `group-overlap` findings, runs of two consecutive pushes within minutes of each other, a 14 to 18 min job): the second run starts before the first has stored its result. Candidate fix, not applied (not measurable from the next runs without the ledger): serialize the push runs with a `concurrency` group so a newer push waits instead of re-running the job, or let the second run skip a job that a live run of the same hash is executing.
- Fixes landed: none. `wf ci audit` cannot run here (no `bws`, no ledger credentials).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.15; the newest run 48330693860 (2026-12-09 14:59 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session; the overlapping push runs (concurrency) behind the `should-have-hit` and `group-overlap` findings.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-11

- No new verdict: the scheduled audit run 48599838634 (2026-12-10 17:00 UTC) failed after 52 s in the build of `wf` with `error: no matching package named 'waits' found` (exit 101), so no `ci-audit` artifact exists. The newest verdict is still run 48332713516 (2026-12-09 15:09 UTC), logged on 2026-12-10 (110 hard). Cause read from the log: the `wf` build resolves crates from the private registry `mla`, and the crate `waits` (added to the registry index on `dev` in `registry/index/wa/it/waits`, today's merge) is not in the registry state the scheduled run builds from. Scheduled workflows run from `main`, which does not have `dev`'s registry changes yet, so a `main` that names `waits` before its index lacks it (or a stale cache of the index) breaks the build. Same shape as the `rca-core` failure of 2026-11-16 to 2026-11-24 in `track-contracts.yml`.
- Fixes landed: none (the cause sits in the registry or in the `dev` to `main` parity, not in the audit session's scope). Owner item: merge `dev` to `main` so the registry index and the manifests agree, or publish `waits` to `mla` before `main` references it.
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.15; the newest run 48599087308 (2026-12-10 16:56 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session; overlapping push runs behind the `should-have-hit` findings; the `waits` registry break of the audit run.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-12

- No new verdict for the second night: the scheduled audit run 48847284601 (2026-12-11 18:26 UTC) failed after 1 min with the same error as 2026-12-11, `no matching package named 'waits' found` (build of `wf` from the `mla` registry), so no `ci-audit` artifact exists. The newest valid verdict is still run 48332713516 (2026-12-09 15:09 UTC, 110 hard), now 3 days old.
- Fixes landed: none. Owner item unchanged: the scheduled runs build from `main`, which does not hold `dev`'s registry changes (`waits`, and today `fuzzer-store` in the index); merge `dev` to `main`, or publish the crates to `mla` before `main` names them.
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.15; the newest run 48846026964 (2026-12-11 18:19 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session; overlapping push runs behind the `should-have-hit` findings; the `waits` registry break of the audit run (second night).
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-13

- No new verdict for the third night: the scheduled audit run 49001423666 (2026-12-12 17:04 UTC) failed after 1 min 20 s with `error: no matching package named 'fuzzer-store' found` (earlier nights: `waits`). The newest valid verdict is still run 48332713516 (2026-12-09 15:09 UTC, 110 hard), now 4 days old.
- Cause confirmed: each night a different crate that `dev` added to the `mla` registry index (`registry/index/...`) is missing where the scheduled run builds, because schedules build from `main`, and `main` (head 25c896ec, 2026-12-12 02:34 +0100) is 51 commits behind `dev`. The standing `dev → main` PR is #132 (open, not draft, updated 2026-12-13 04:43 UTC): merging it is the fix for the audit and for `track-contracts`. Owner item: merge #132.
- Fixes landed: none (merging `dev` into `main` is the owner's decision).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.16; the newest run 49000817265 (2026-12-12 16:58 UTC) again refused the default marker (`11 sets named: at most 8 per commit`; this check runs on `main`, so it also lags).
- Owner items (still open): merge #132 `dev → main`; the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `bws`/vault credentials for this session; overlapping push runs behind the `should-have-hit` findings.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-14

- No new verdict for the fourth night: two scheduled audit runs failed on 2026-12-13 (49133120756 at 16:17 UTC after 55 s, 49146241254 at 18:21 UTC after 1 min 6 s) with `error: no matching package named 'fuzzer-store' found`. The newest valid verdict is still run 48332713516 (2026-12-09 15:09 UTC, 255 findings, 110 hard), now 5 days old.
- State of the gap: `origin/main` is now 191 commits behind `origin/dev` (the count I recorded on 2026-12-13, 51, came from a stale `origin/main` ref fetched before that check). The standing `dev → main` PR #132 is still open (updated 2026-12-14 04:41 UTC). `dev` keeps adding registry crates (`model-call` today), so every night one more is missing on `main`. Owner item: merge #132.
- Fixes landed: none (the merge is the owner's decision).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.16; run 49132097665 (2026-12-13 16:08 UTC, 5 min 18 s) again refused the default marker (`11 sets named: at most 8 per commit`); that also runs on `main`.
- Sandbox notes: `actionlint` was missing here, which made the pre-commit `ci-graph` gate fail (6 violations); `mise install actionlint` fixes it but the binary is not on `PATH` (`/root/.local/share/mise/installs/actionlint/1.7.7`), so commits need `PATH` extended. `bws` stays uninstallable: `mise.toml` pins `ubi:bitwarden/sdk-sm`, and the `ubi` backend was removed from mise (replacement: `github:bitwarden/sdk-sm`; same for `ubi:mozilla/sccache`). That is why this session has had no vault access since 2026-11-14 (`wf ci audit`, `wf vm stock`). Owner item: update `mise.toml` to the `github:` backend.
- Owner items (still open): merge #132; `mise.toml` `ubi:` to `github:`; the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; overlapping push runs behind the `should-have-hit` findings.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-14, library update check (weekly tick, `docs/runbooks/library-update-check.md`)

- `wf check --library-versions`: green (0 violations; 3 known baseline entries: `clis/wf-kit` and `clis/wf-login` unregistered, `mimic-script-host` 0.1.8 to 0.1.10 skipped a release).
- `wf lib outdated --json`: 39 libraries, 6 with lagging consumers, 0 manifest mismatches. Lagging: `service-kit` 0.1.7 (4 backend services on 0.1.6), `telemetry` 0.1.6 (`clis` and `vnc-auth-capture/listener` on 0.1.4), `waits` 0.3.1 (10 consumers on 0.2.2 / 0.2.3 / 0.3.0, three releases behind for the backend services), `agent-api-service` and `agent-api-client` 0.1.2 (`clis` on 0.1.1), `exec-testkit` 0.1.3 (`backend/remote-chat-agent` and `clis` on 0.1.2). Consumers raised this tick: none. Raising them needs each consumer's tests to pass (cargo in several workspaces) and a `Cargo.lock` commit; not started in this session (the `waits` jump is three releases and `waits` appeared in the registry only this week, so it needs a test run first). Third-party `cargo outdated` (step 3): not run (no round-robin state kept; next tick starts with `backend`).

## 2026-12-15

- No new verdict for the fifth night: the scheduled audit run 49351450136 (2026-12-14 17:44 UTC, 1 min 3 s) failed again with `error: no matching package named 'fuzzer-store' found`. The newest valid verdict is still run 48332713516 (2026-12-09 15:09 UTC, 255 findings, 110 hard), now 6 days old.
- The gap keeps widening: `origin/main` is 445 commits behind `origin/dev` (191 on 2026-12-14). PR #132 `dev → main` is still open (updated 2026-12-15 04:40 UTC). Owner item: merge #132; until then the scheduled audit and tracker run on a `main` that lacks the registry index entries of `dev`.
- Fixes landed: none.
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.16; run 49349752990 (2026-12-14 17:36 UTC, 6 min 46 s) again refused the default marker (`11 sets named: at most 8 per commit`).
- Owner items (still open): merge #132; `mise.toml` `ubi:` to `github:`; the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; overlapping push runs behind the `should-have-hit` findings; the library lag listed on 2026-12-14.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).

## 2026-12-16

- No new verdict for the sixth night: the scheduled audit run 49657009759 (2026-12-15 21:54 UTC, 44 s) failed again with `no matching package named 'fuzzer-store' found`. The newest valid verdict is still run 48332713516 (2026-12-09 15:09 UTC, 110 hard), now 7 days old.
- `origin/main` is 552 commits behind `origin/dev` (445 yesterday); PR #132 `dev → main` is still open (updated 2026-12-16 04:29 UTC). The cause and the fix are unchanged from 2026-12-13: merge #132.
- Tracker: unchanged. t3 pinned 0.1.9, latest 0.1.16; run 49655529558 (2026-12-15 21:47 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- Fixes landed: none. Owner items unchanged (see 2026-12-15).

## 2026-12-18 (two ticks delivered together: 2026-12-17 and 2026-12-18)

- Registry break over: PR #132 `dev → main` merged on 2026-12-16 13:00 UTC, and the audit run 49809547833 (2026-12-16 13:37 UTC, 36 min) built and ran, the first valid verdict since 2026-12-09. The standing PR is now #135 (open, updated 2026-12-18 04:29 UTC); `origin/dev` is 695 commits ahead of `origin/main` again, so the same break returns when `dev` adds the next crate to the registry index. Owner item: merge #135 regularly (at least weekly, since schedules read `main`).
- Verdict, run 49809547833 (2026-12-16, judged 50 runs): `ok: false`, 3092 findings, 2226 hard: 1394 `should-have-hit`, 827 `degraded` (sample message: "the build cache went cold (credential)"), 2 `seeded-lost`, 3 `group-overlap`, 1 `slower-same-work`, 865 `replayed-nothing`. By far the worst verdict on record (the window held a week of unjudged `dev` runs, so the counts are about 10 times a normal night). Largest waste: `crate-pipeline:cargo-contract-nx_cache` (685 s), `crate-t3-serve:replay-t3-core-core` (660 s), `...core_orchestration` (607 s). The 827 `degraded` findings share one cause worth reading first: the build cache went cold because of a credential (a cache credential missing or expired in some jobs), which would also explain the `should-have-hit` misses of the earlier weeks.
- The audit run of 2026-12-17 08:39 UTC (50012261496) failed after 6 min with exit code 2 in the audit step; no artifact. Cause not read from the log (the log lines found were the cache restore settings only).
- Fixes landed: none. Candidate first fix, for an owner or a session with the vault: find which job lost the cache credential and why (`degraded: the build cache went cold (credential)`).
- Earlier fixes checked: none listed in the last 7 days.
- Tracker: unchanged (the cap is the remaining blocker now that the registry resolves): t3 pinned 0.1.9, latest 0.1.16; run 50011098640 (2026-12-17 08:32 UTC) again refused the default marker (`11 sets named: at most 8 per commit`).
- The staged entry of 2026-12-16 (below the previous one) was held back by the pre-commit budget gate (`arbitrary-waits` and `unbounded-calls` on `dev`); it lands with this one.
- Owner items (still open): merge #135 regularly; the cache credential behind `degraded`; the 8-set default of `track-contracts.yml`; the `corpus.json` glob in the record leg of the `recorded` sets; `mise.toml` `ubi:` to `github:`.
- Not recorded in inbox issue `#79` (`gh issue` is blocked in this session).
