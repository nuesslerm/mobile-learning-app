# Mobile app DFS coverage and usability

Tracked in [#130](https://github.com/nuesslerm/mobile-learning-app/issues/130).

## Resumed crawl

The iPhone 15 Pro browser frame loaded seven saved graphs from SQLite against app export `55d0d47a6`. The two active browser sessions reset origin storage between restored branches. The fixture boundaries were loopback. Existing verified actions stayed in the graph and only unvisited eligible actions spent the new exploration budget. Replaying a checkpoint path can still dispatch its earlier actions to restore that branch.

| Fixture | Known before | Newly verified | Newly blocked | New fingerprints | Total verified | Total blocked | Pending | Recording bundle |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| coding-agent-light | 148 | 45 | 0 | 3 | 193 | 17 | 37 | `run-f48f5650a338f91f` |
| dashboards-light | 47 | 44 | 0 | 7 | 91 | 68 | 659 | `run-c9b1c69a12d041ef` |
| editor-dark | 81 | 45 | 0 | 18 | 126 | 34 | 751 | `run-4d7ca65f71ade8e9` |
| handwriting-light | 99 | 42 | 3 | 14 | 141 | 24 | 527 | `run-2d4b1f24ce047b53` |
| library-light | 85 | 44 | 0 | 10 | 129 | 80 | 938 | `run-3589ae0fee7b1a60` |
| settings-dark | 58 | 44 | 0 | 7 | 102 | 67 | 664 | `run-708593e1e762765b` |
| tamil-dark | 155 | 45 | 0 | 8 | 200 | 10 | 692 | `run-416f86a1f29c3ee3` |


The latest sweep retained 673 verified fixture-scoped pairs and attempted 312 new pairs. It verified 309, blocked three and added 67 fingerprints. The combined frontier has 982 verified pairs, 300 blocked pairs and 4,268 pending pairs. The pending count includes 917 occluded actions deferred until reachable. The three new blocks came from failures to restore a scroll checkpoint en route to another action. The recovery run below exercised all three actions. The original seven graph IDs used distinct fixture policies. In the separate compatible-root probe, the two roots offered seven fixture-scoped entries, which reduced to four distinct screen/action pairs. Two distinct pairs were verified and the alternate root reused one verified transition.

| Fixture | Seed and declared boundaries |
| --- | --- |
| Library and editor | Signed-out public learning catalog and a preselected Two Sum task. Default flags, light Library and dark editor. Draft state reset when restoring a branch. No remote submission or account actions. |
| Tamil and handwriting | Local course and alphabet with default progress reset. Dark course and light handwriting. A dedicated handwriting fixture opened a review, drew on its surface, and reached Good size and placement. |
| Settings and Dashboards | Default local preferences with the dark Settings and light Dashboards roots. Destructive account actions and external links were excluded. |
| Coding Agent and desktop | Signed-out Coding Agent in the broad sweep. Separate loopback desktop fixtures started authenticated with synthetic pairing tokens. The empty fixture reached No workspaces and the populated fixture opened the seeded chat. Writes stayed on the local fixtures. Native camera permission prompts are outside this web fixture. |

The editor recording includes the keyboard dismiss and three anchored swipes. The dedicated gesture tour verifies Pip drags to both side docks and the bottom dock, sheet dismissal and both scroll directions. Their before and after frames preserve visual changes that can leave the accessibility fingerprint unchanged. `run-2465f381ecb1441b` · `run-ee2a1211f2243015` · `run-a6220795bdc2865c` · `run-e1f744887c628d8c` · `run-272ef5123784ddba`.

The dataset preserves all 354 indexed hierarchy references and has screenshots for 353 of those snapshots. The archive resolves both checkpoint screenshots for all 9,206 indexed path steps and connects 25 recording-run receipts to screenshots by their crawl. One legacy alphabet checkpoint has hierarchy evidence and no verified route or image. It remains identified as missing. The frontier remains open for later exploration.

## Recorded usability findings

| User goal | What the run showed | Change and verification |
| --- | --- | --- |
| Start reviewing an Expressions task | The Tamil dock covered the intended tap point on the fourth “Study as flash cards” link. The failed run and screenshot show Library intercepting the tap. Quizlet puts a persistent study action in the set detail. CapWords gives the review its own screen and keeps global navigation clear of the study controls. [Quizlet study set](https://mobbin.com/flows/abcb946e-2734-44ed-b125-978f565a5291?tab=screens) · [CapWords daily review](https://mobbin.com/flows/18f20f06-f2e7-451c-9b26-fed16f5c6fd4?tab=screens) | The Tamil task list now scrolls in the space above the dock. A shorter header keeps the same Expressions link reachable without scrolling. On the iPhone 15 Pro browser frame, the bottom of the link was at 742 CSS pixels and the Library tab started at 777. The same six recorded actions reached the next card and kept its rating controls visible. |
| Draw a handwriting stroke | The longest path from the handwriting fixture left Tamil through the drawer, visited Coding Agent and Dashboards, then scrolled DS Golden Tests. Strict replay detected drift on this detour. The saved final view showed the `sheet-plain` row where a fresh run still exposed the `onboarding` row at the other viewport boundary. | The named handwriting check uses two actions, opening the review and swiping the drawing surface. Its replay confirmed visible guidance after drawing. Preserve the exploratory path and failed check as evidence of a separate scrolling deviation. |
| Recover from a rejected pairing code or an empty workspace list | The onboarding pilot recorded one extra action to return to paste entry and an empty catalog with no visible next step. [Onboarding comparison](./2026-12-11-fuzzer-crawl-onboarding.md) | Retry opens the code field directly, scanner recovery remains available, and the empty list shows guidance and a refresh action. The original and revised recordings preserve the two retry routes. |

The browser DFS flags same-fingerprint actions for review. A gesture that draws on the canvas can produce the same accessibility fingerprint while changing the image, so review before and after frames before classifying a control as a no-op. The handwriting finding compares the stated goal and its completion check with the recorded route. The sweep flagged 332 same-fingerprint actions for inspection. Calendar is a deliberate disabled tab and shares the visible color of enabled tabs. Discuss opens an external site that the loopback fixture blocks. Both appeared in the candidate list. The captured drawer route gives a reproducible detour, while the verified paths leave broad claims about navigation traps or inconsistent destinations open. [Library dock behavior](../../frontend/mla-tamagui/features/leetcode/ui/library/LibraryDock.tsx)

## Replay evidence

| Check | Evidence |
| --- | --- |
| Tamil flashcard overlap | Original failure `run-cf4f9d651c78224b`, same-build checkpoint replay with browser hit testing `run-f965ed156e963cd5`, revised app layout and same six user actions `run-fad6918c78a5386a`. [Browser hit testing change](https://github.com/nuesslerm/mobile-learning-app/commit/fc6b4f428) |
| Handwriting and scroll drift | Clean drift receipts `run-45a4c0c2a8e6a01f` and `run-016468aa1b106a13`. Named stroke and feedback `run-272ef5123784ddba`. The strict requeue run preserved the prior edge and listed seven dependent routes in `run-6eec4e7acf02ed9c`. With a fresh route directly into DS Golden Tests, the browser reached `sheet-plain` in two swipes on all three resets using the visible row as the stop condition. `run-118a8ad731582c8f`. |
| Hosted index readback | The `confirm-review` journey restored one saved action from a downloaded SQLite artifact. Its before and after screenshots matched the archive manifest, and a fresh Chromium replay showed “Review complete.” Replay `run-015f3e3b9bbbdfee`. [SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48921173941/artifacts/16594611091) · [Screenshot archive](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48921173941/artifacts/16594566387) |
| Two-build metrics | The same one-action control reached the explicit destination on both builds with zero detours, blocked steps or deviations. Times of 1,231 ms and 1,301 ms are single observations. `run-cdc8d03264b2cb72`. |

Use `wf fuzzer dataset journey` to retrieve named paths by fixture and build. Use `wf fuzzer dataset compare` for step counts, observed durations, detours and deviations. Use `wf fuzzer dataset screenshot` to recover an archived frame from its stored screen fingerprint. Keep the fixture, platform and build identity when comparing captures.

The revised Tamil path was also discovered with DFS, saved to SQLite and replayed from the clean fixture. The six-action replay checked both the next-card count and the visible rating control in 8.15 seconds. The same six-action path passed on a fresh iPhone 17 simulator against the published app. The native hierarchy and screenshot confirmed the flashcard link cleared the dock. `run-a613c96b147fbbf4`. [Tamil EAS Update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/642a3520-1d79-455d-9910-5970b454ea18) The bundle preserves the recording, screen captures, hierarchies and both receipts. `run-29745da80bc3c373`.

## Published onboarding update

The iPhone 17 simulator ran the exact Expo update group below. Its source revision contains the landed onboarding change with no intervening frontend app or library edits. The test drove the invalid-code path, checked that the background paste control was hidden, verified that the scanner remained available, and returned directly to the code field. It paired to a loopback fixture, opened the empty workspace catalog, checked the guidance, and verified that Refresh workspaces made another catalog request. The recording and both screenshots are in `run-cfda2f4867a8622f`. [EAS Update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/a7a4b343-49d9-4dd8-9cfe-ad0200977969) · [Hosted publish](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48844764892)

## Archive and restore a sweep

Use the crawl stores in their original order with `wf fuzzer dataset import`, then package the screenshots with `wf fuzzer dataset archive`. The repository artifact job reads the screenshot tar, SQLite index, fixture catalog and plans, probe coordinates, and checksums from `refs/wf/state` under `fuzzer/evidence/<dev-commit>/`. The commit's `[fuzzer-evidence]` marker runs the job on the next push. A `Fuzzer-Evidence: <dev-commit>` trailer can reuse an existing staged dataset. The job verifies the staged hashes and uploads the tar. It then uses the returned artifact ID to link and read back a screen through the SQLite index before uploading that index alongside the fixture catalog and plans. The checkout receives the data through the state ref and the source branch contains the publisher and report. [Artifact workflow](https://github.com/nuesslerm/mobile-learning-app/blob/dev/.github/workflows/pipeline.yml)

The published sweep archive contains 423 compressed screenshots. The hosted job downloaded the tar, verified its hash, linked it to the database, and recovered a 1254 × 2748 screenshot. The linked index includes the fixture catalog and passed SQLite integrity verification after download. [Screenshot tar](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48926391758/artifacts/16595119726) · [SQLite index and fixture catalog](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48926391758/artifacts/16595114708) · [Hosted verification](https://github.com/nuesslerm/mobile-learning-app/actions/runs/48926391758/job/150479445524)

## Recovery of three misclassified actions

The previous sweep saved two swipes and a Favorites tap as blocked when their DFS restoration detoured through DS Golden Tests. One checkpoint had the same DOM and accessibility hierarchy but a different discovered action set. The scroll checkpoints sometimes lost a DOM mirror at the viewport edge while the ordered accessibility tree stayed the same.

Replay now compares the saved browser hierarchy when the fingerprint differs. The route, landmarks, overlays and projected state must match. After a scroll it can accept a clipped DOM representation of a button already present in the unchanged accessibility tree. The next recorded action must still be available. The capture records the expected and observed fingerprints and the reason for accepting the match. On backtracking, DFS follows a shortest already verified route to the selected branch. A restoration failure leaves the intended action pending. The old failure receipts remain in the graph.

The clean recorded retry dispatched both swipes and the Favorites tap. Their routes from the fixture root took 8, 8 and 6 actions respectively, down from saved DFS routes of 20, 20 and 18 actions. The swipes left the action sheets at the same fingerprint. A separate clean run added the problem to Favorites and reopened the sheet to verify “Already in the list.” The four-step DS Golden Tests route also replayed using only the hierarchy from the downloaded SQLite index. The test suite checks that a changed accessibility control, missing next action, or a genuine content change still stops replay. Recording bundles `run-5b3cb0ff2ed86571`, `run-873bcac5cb2ff964`, and `run-e6f77fc4fdfa5327`.

## Reconciled browser archive checkpoints

Checkpoint 07 passed hosted readback across **10,856 snapshots** and both endpoints of **1,040,868 path steps**. Chromium replayed the 16-step Tamil Greetings journey, the four-step Coding Agent slash-command journey, and the newly reconciled four-step Tamil Review Again branch from the downloaded index. All matched their saved destinations. [SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49236464340/artifacts/16726554636) · [Screenshot supplement](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49236464340/artifacts/16727518546).

Checkpoint 08 adds **829 rooted transitions** across **21 graphs**. Local readback found **9,214 lossless WebP images** in the **845.21 MiB** compact tar and resolved every screenshot and hierarchy for **11,165 snapshots** and both endpoints of **1,068,728 path steps**. The hosted supplement packages **309 new images** in **31.72 MiB** alongside the full SQLite index. The index includes **1,543 recording links**, with 303 added from published test bundles. A repeat import added zero rows, and all 434 saved graph rows matched byte-for-byte before and after the recording import. The saved browser frontier remains open. [Coverage and publication status](https://github.com/nuesslerm/mobile-learning-app/issues/130).

From the checkpoint 08 index, clean Chromium replayed four exact steps to the current dark-mode Symbol Bar settings fingerprint. The graph retains the separate historical viewport for later recovery. Independent ranked continuations from checkpoint 08 added 62 dark and 64 light normalized-editor transitions with zero restore misses. Test runs `run-62401d71f6c69c49` and `run-78e9a6fa6bddf67b`.

Checkpoint 09 adds **387 rooted transitions** across **nine graphs**. Local readback resolved **11,346 snapshots** and both endpoints of **1,071,220 path steps**. The **865.41 MiB** compact tar contains **9,395 images**. The staged **20.21 MiB** supplement adds **181 images**. The full index contains **1,555 recording links**. A repeat import added zero rows and preserved all 434 saved graph rows byte-for-byte.

From the local index, Chromium replayed Tamil First Steps and Library Algorithms to their exact destinations. A separate Showcase-to-Library replay reached a different Depth-First Search fingerprint. Its saved edge and failed replay receipt remain available for reverification. Test runs `run-ef8fdd49b4657639`, `run-a83818f3ab51d59b`, and `run-0abd7874927f8471`, respectively.

Checkpoint 09 passed independent GitHub readback. The downloaded index resolved **11,346 snapshots** and both endpoints of **1,071,220 path steps**, including **1,555 recording links**. Clean Chromium replayed Tamil First Steps in one exact step and Library Algorithms in two exact steps. [SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49241300679/artifacts/16729477420) · [Screenshot supplement](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49241300679/artifacts/16729712776).

Checkpoint 10 preserves **755 rooted transitions** across **16 graphs**. Local readback found **9,674 images** in the **891.52 MiB** compact tar and resolved **11,627 snapshots** and both endpoints of **1,076,731 path steps**. The hosted supplement packages **279 new images** in **26.12 MiB** with the full SQLite index. The index includes **1,580 recording links**, with 340 added from published test bundles.

Use `wf fuzzer dataset detached` to see which missing edges have archived rooted witnesses. The checkpoint 09 audit attributed **12,355 of 21,143 detached pending actions** to **233** candidate edges across the 73 published fixtures. The remaining actions still need a rooted witness. The current dark classic-toolbar configuration was reached on two resets with its own raw fingerprint. The historical branch remains open.

Checkpoint 10 passed independent GitHub readback. The downloaded index resolved **11,627 snapshots** and both endpoints of **1,076,731 path steps**, including **1,580 recording links**. Chromium replayed both rendered Depth-First Search and Hash Table destinations in two exact steps each. Test runs `run-5a7c10c563239c04` and `run-2dd16204c301729e`. [SQLite index](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49245069850/artifacts/16731587302) · [Screenshot supplement](https://github.com/nuesslerm/mobile-learning-app/actions/runs/49245069850/artifacts/16731840558).

The completed 61-fixture pass reached every exact starting fingerprint. Each fixture added coverage, for **2,726 net transitions** and **182 deeper restore misses** in working copies. Checkpoint 11 incorporates **1,061 additional rooted transitions** across **25 graphs**. Local readback found **10,039 images** in the **925.02 MiB** compact tar and resolved **11,992 snapshots** and both endpoints of **1,091,906 path steps**. The **33.51 MiB** supplement adds **365 images**. SQLite contains **1,619 recording links**. [Coverage and publication status](https://github.com/nuesslerm/mobile-learning-app/issues/130).
