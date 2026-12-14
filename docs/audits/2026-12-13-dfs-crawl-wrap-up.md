# Mobile app DFS crawl wrap-up

The crawl stopped at saved checkpoints on 2026-12-13 19:05 UTC. This report covers what it captured through that point and keeps the remaining frontier available for a later run. [GitHub issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

## Coverage at shutdown

**28.6% of the reachable action frontier was verified.** The stored graphs held 22,614 verified reachable actions and 56,478 eligible reachable actions across 73 light and dark browser fixtures. Ten fixtures had no reachable eligible actions left. New paths can change the denominator.

| Area by fixture entry | Fixtures | Verified reachable | Eligible | Frontier empty |
| --- | ---: | ---: | ---: | ---: |
| Coding Agent | 16 | 4,705 | 8,100 | 2 |
| Dashboards | 9 | 3,437 | 6,581 | 2 |
| Design-system golden tests | 2 | 404 | 561 | 0 |
| Library and editor | 26 | 7,968 | 21,148 | 4 |
| Settings and account | 5 | 2,438 | 8,005 | 0 |
| Showcase | 4 | 747 | 3,347 | 0 |
| Tamil | 11 | 2,915 | 8,736 | 2 |

The saved graphs contain **5,884 distinct screen fingerprints** and 25,005 verified fixture-scoped actions in total. 23,640 pending actions sit behind paths that currently lack a verified route from reset. The graphs also retain 111 blocked actions and 65,725 occurrences where a control was covered or otherwise unavailable in the recorded viewport. The reachable percentage uses the verified and eligible reachable counts above.

SQLite holds 26,816 recorded path entries, 17,826 shortest-path entries, and 1,826,532 ordered step references. Those indexes can share transitions. The local readback resolved a screenshot file and hierarchy row for all 9,521 snapshots in this census.

## Paths worth keeping

| User task | What the run established | Evidence |
| --- | --- | --- |
| Recover from an invalid pairing code | The revised flow returned directly to code entry, preserved the QR fallback, and exposed Refresh workspaces when the catalog was empty. Verified in both browser themes and on a disposable iPhone simulator. | [Onboarding and Mobbin pilot](2026-12-11-fuzzer-crawl-onboarding.md) · [Simulator update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/a7a4b343-49d9-4dd8-9cfe-ad0200977969) |
| Hold, reorder, and resume a Coding Agent queue | From the sidebar to the seeded Notes thread, the simulator moved Bravo ahead of Alpha, resumed the queue and displayed both replies. The service recorded one start and finish for each turn in the reordered sequence. | run-6b011989117c10f1 · [Exact iOS update job](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49134008147/job/151145216518) |
| Find and complete a Tamil learning task | Clean Chromium replay matched all 16 saved Tamil Greetings checkpoints and verified completion. A separate six-action route verified the flashcard link stayed clear of the dock in the simulator. The handwriting route also verified two pen-width changes and opening Check strokes. | run-4d1987b78fe8122c, run-a613c96b147fbbf4, run-c6d0ac9e18e9fd4a · [Tamil usability findings](2026-12-12-dfs-usability.md) |
| Save to a specific list when names match | Two 14-action paths in each theme selected different rows with identical names. After reopening Add to List, only the selected row showed Already in the list. Both saved paths replayed after the raw IDs changed. Separate hosted-index replays verified that list membership survived reload. | run-29190ac65168eb8f, run-2fe730d8ab592a9d, run-2f063ef8a8c2515a, run-201845ae53ee639f · [Selector fix](https://github.com/nuesslerm/mobile-learning-app/commit/017178ebe6d65e4360e1557aff8585eb28158666) |
| Return from the editor with changes and customize the Symbol Bar | Chromium replayed the six-action Unsaved changes path. A separate scoped drag moved group three to the second slot and matched the exact archived result twice in each theme. | run-ac390190b42fa197, run-88d8410abcd62926, run-54d3300d104ea082 · [Saved gesture fix](https://github.com/nuesslerm/mobile-learning-app/commit/ba23dc8a7506d46511e4749ea99112da09367c38) |
| Navigate Dashboards and dismiss a sheet | A clean browser matched the hosted fingerprint for Infrastructure from the Dashboards sidebar entry. The Showcase fixture also verified dismissing a sheet with a swipe. | run-ae4c99a3105c599e, run-f81138e28242b157 · [Hosted checkpoint](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49039290976) |

The simulator checks cover the pinned update and observed interactions. Physical iPhone QR scanning remains deferred. The hosted CLI flow suite passed on the calibrated-swipe revision. The hosted run for registered browser IDs stopped in the build job when an external package feed returned HTTP 403. [Hosted CLI run](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49146439445) · [Package setup failure](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49149127519/job/151191732903)

## What cost time

- **Repeated fixture mutations.** One dark Library batch took 31.5 minutes. Three Library roots had paths of 98–123 actions that confirmed the same synthetic list name 29–38 times. The next-action ordering trial kept all 3,689 eligible actions and moved the immediate restore depths from 72, 124 and 38 to 11, 11 and 8. Bundles run-6502309f97167dd8 and run-930fe39584e0356a.
- **Expensive restores to a slightly different viewport.** In dark Tamil, hundreds of pending Review actions shared an approach with five swipes. A seven-action route reached and replayed the exact Review checkpoint, saving one action on each restore and preserving the original path. Bundle run-e3a3a8b2e1bfdb8d.
- **Presentation changes can dominate fingerprint counts.** Landing versus resting mascot poses and offscreen duplicate list rows generated more checkpoints. Some were presentation-only. Other cases exposed genuinely distinct membership effects. The duplicate-row test is evidence for preserving actions with distinct state changes even when labels match. Bundles run-1ad2d003ab776fb5 and run-dcccb3cacae6c826.

## A smaller next-pass experiment

Start from an explicit user task and its observable success or recovery condition. Include release-critical tasks, state changes with possible data loss, and one representative journey per sidebar area. Use their shortest verified prefixes before expanding gestures, alternate inputs or error paths.

Within each priority tier, rank candidates by expected new evidence per minute. Give credit for a new completed task, a distinct visible or persisted state change, a reproducible failure, or a gap in platform coverage. Estimate cost from the recorded prefix length, restore failures and runtime. Repeated inputs that yield the same visible controls and effect can wait behind unexplored tasks. Keep the saved screenshots and paths available for comparison.

Compare this ordering with plain DFS under the same wall-clock budget. Count verified task completions, actionable findings with clean replays, and median time to the first result. Report raw screenshot and fingerprint counts alongside those measures.

## Evidence and retained work

The latest independently verified hosted archive is the **635.17 MiB interim checkpoint**. It contains 7,196 lossless WebP files. Its SQLite index resolves a screenshot and a hierarchy at both ends of all 939,815 indexed steps, and the downloaded tar matched the published SHA-256. The shutdown census above includes newer locally stored paths. [Hosted screenshot tar](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49136984148/artifacts/16685394633) · [Hosted SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49136984148/artifacts/16686122135)

The saved frontier and the final exhaustive archive remain open on #130. This report is the handoff for reevaluating where the next run should spend its time.

## Recovered browser checkpoint · December 14

The hosted replay index was older than the shutdown census. The rebuilt pinned browser export and the archived inputs restored the original Settings and Dashboards root fingerprints and hierarchies. Replaying into Performance also reached the exact saved fingerprint after the server began returning the archived report and used the recorded clock. The Settings and Dashboards batches each added 24 verified transitions.

The first ranked pass matched all 51 of its archived roots. It added a verified transition for 39 fixtures. Four fixtures still had a pending action after a deeper restore mismatch. Eight had no reachable pending action in the archived revision. Separate restores matched the two classic toolbar and two onboarding roots and added one transition per fixture. Both archived voice editor roots matched and had no reachable pending actions. Root revalidation leaves any detached actions pending.

The supplemental checkpoint imports 52 monotonic graph updates into a copy of the hosted SQLite index. It adds 98 transition records and 118 distinct lossless WebP files in a **15.77 MiB** tar. The local readback matched the updated graph edges and resolved a hierarchy and a screenshot reference at both ends of all 955,052 saved steps. Old screenshot references still resolve against the hosted 635.17 MiB archive. The supplemental archive is a recovery point for the running crawl. The exhaustive census and final compact archive are still pending.

## Continued browser checkpoint · December 14

The 21-fixture pass matched every archived root and verified 504 transitions without a restore miss. In dark-mode Performance, a calibrated scroll reached an archived viewport twice. The saved Back control returned to the same Dashboards fingerprint both times. The recorded calibration preserved the earlier gesture and added two edges. In light mode, the expected viewport and Back destination matched once, and the next restore drifted. [Dark Performance proof](https://github.com/nuesslerm/mobile-learning-app/issues/130)

The consolidated local checkpoint integrates 932 additional transitions across 53 graph updates. Its 695.23 MiB tar contains 7,752 distinct lossless WebP files. SQLite readback resolved all 9,744 snapshots and both endpoints of 969,139 saved steps. A supplemental 48.79 MiB tar contains 488 screenshots whose current versions were absent from the two hosted archives. The complete archive and remaining eligible actions stay on the issue checklist.

## Reconstructed fixture checkpoint · December 14

The 52-fixture browser pass matched every starting fingerprint, added a net 803 transitions to the working copies, and recorded 30 deeper restore misses. Each run has a recording receipt. Fresh Chromium runs also matched the published starting fingerprints for the five fixtures with missing historical raw graphs. The Tamil post-review reset was reconstructed from 83 archived answers checked against their recorded prompts. Its wider run and a guided replay of a published branch share the exact starting fingerprint. Their merged graph retains 47 verified transitions, including five unique to the guided replay.

The latest verified local checkpoint includes raw graphs for all 73 published browser fixture names. It integrates 2,114 additional transitions across 58 graph updates. The 758.33 MiB archive holds 8,346 distinct lossless WebP images. Readback resolved every screenshot and hierarchy for 10,311 snapshots and both endpoints of 1,005,271 stored steps. During compaction, the original tar supplied an older screenshot whose exact hash was still required by a retained graph. The 66.48 MiB supplement carries 626 distinct images and the updated SQLite index. The frontier still has reachable pending and deferred actions, and the original late raw recordings remain unavailable. [Live coverage checklist](https://github.com/nuesslerm/mobile-learning-app/issues/130)

For the preceding hosted checkpoint, the downloaded SQLite index reproduced all 16 Tamil Greetings steps and all four Coding Agent slash-command steps. Both journeys reached their saved screen fingerprints and passed their completion checks. The two journey graphs are identical in the newer local index. [Verified prior supplement](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49225859022/artifacts/16722498680) · [Verified prior SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49225859022/artifacts/16722917594)

## Versioned screenshot checkpoint · December 14

The 53-fixture ranked pass reproduced every starting fingerprint, added a net 1,216 transitions to the working copies, and recorded 60 deeper restore misses. The next local archive preserves 3,025 additional transitions across 58 graph updates. It contains 8,712 distinct lossless WebP images in 793.05 MiB. Readback resolved every screenshot and hierarchy for 10,657 snapshots and both endpoints of 1,027,997 saved steps.

Two Settings fixtures reference the same source path and screen fingerprint with different capture hashes. One About screenshot shows the recorded tap marker. The other shows the clean screen. Compaction retained both indexed versions in the same archive, and a copy of the pre-migration SQLite index returned the correct image for each fixture while retaining all 9,301 previously registered screenshot rows. The new supplemental tar adds 395 images in 36.82 MiB. Its compressed SQLite staging file is 156.17 MiB and expands to the exact verified index. [Coverage checklist](https://github.com/nuesslerm/mobile-learning-app/issues/130)

## Reconciled browser checkpoint · December 14

Eleven working graphs added 395 rooted transitions to the compact checkpoint. Each added transition had a saved path from its fixture's matching root. The merge retained every previous transition and its evidence. The compact tar is 813.49 MiB and contains 8,905 distinct lossless WebP images. Independent readback resolved 10,856 snapshots and both endpoints of 1,040,868 path steps. The supplemental archive contains 197 new or replaced images in 20.80 MiB.

Readback of the previous hosted index resolved both About captures with their exact hashes. From that same downloaded index, Chromium replayed the calibrated Golden Tests Source Control route and both complete Tamil Greetings and Coding Agent slash-command journeys. [Hosted screenshot supplement](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49234157719/artifacts/16727275231) · [Hosted SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49234157719/artifacts/16726693524).
