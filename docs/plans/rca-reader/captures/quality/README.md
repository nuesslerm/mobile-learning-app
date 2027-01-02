# Python tuning on real desktop captures

[Trial data](preflight.json) · [Pilot baseline](../comparison/hosted.json) · [Expansion](../expanded/results.json) · [Reader replay guide](../journeys/replay/README.md) · [Design-note reliability](reliability.md)

## Prompt trials

The same four pairs ran through local RCA with real inference and the exported web Reader. All 24 submissions are exploratory. Keep them out of the three-mode comparison. Only the last set of changes shipped in [the service revision](https://github.com/nuesslerm/mobile-learning-app/commit/fe62496503cb5fd801ded269f0c3e5d12e33c13f), which adds an explicit direction check for paths computed from a destination.

| Trial | Completed | Small checks | What changed and what failed |
|---|---:|---:|---|
| improved | 6/8 | 29/34 | Retry a failed answer on a fresh press. Prefer a feasible solution with imports. Both Flight Discount answers timed out after streaming code. The second program passed, but the answer was incomplete. Oranges stopped before counting the final minute. |
| compact | 8/8 | 31/34 | Put complexity before the example. Shorten pseudocode and the walkthrough. All answers finished. Flight Discount reset the coupon state on the first press and allowed travel against directed edges on the second. |
| invariant | 8/8 | 32/34 | Ask for explicit state, direction and stopping conditions. Both flight programs still allowed the wrong direction. Both failed the asymmetric case. |

These trials change the prompt and draw new samples. They cannot isolate the effect of any single sentence. The flight failure with a correctly transcribed statement was a generation error. Reusing an already failed answer indefinitely was a routing error. A regression test reproduced the latter before the fix. Exact transport retries still reuse the receipt.

## Reading the evidence

Each link below is a **code pane crop** near the end of one press. The original recording includes both panes. Keep the full video on the test Mac because the other pane can contain third-party material. For the uncut replay, select the report ID in the private dashboard. The report hash covers the original video and the clip hash covers the crop. A successful harness run means the observation succeeded, even when the program was wrong.

Match each row to its original acquisition using `prior` and `acquisitionId`. For both presses the runner compared the request's AX, image, kind and text with the original, replacing only the submission identity, timing and sequence metadata and attaching the follow-up to the new discussion. A repeat can display the previous solution without emitting another code event. The sampled time is relative to submission and records a matching code fragment. It is an estimate, never an exact paint time. Only completed programs passing small and larger checks get a first correct code observation. Missing observations remain blank. Overlapping model calls are separate and cancelled attempts can lack usage.

Run the first Python block against the original pilot or expanded vectors in an isolated container. A parsed block from a failed response can earn individual checks but cannot count as a completed solution. For each distinct passing program, also check a 100,000-city chain with cheaper edges pointing backwards, 199,999 full-range additions followed by a point query, a 20,000-bar basin or a 10 × 10 infection starting at one corner, as applicable. The additional check uses one CPU, 384 MiB and a six-second process limit. It checks scaling on one shape and does not prove a complexity bound.

| Code pane crop | RCA | Routing | Checks | Large input | First code | Report |
|---|---|---|---:|---|---:|---|
| [improved-chrome-flight-image-1](reader/improved-chrome-flight-image-1.mp4) | failed | root | 3/4 | — | 30.68 s | `run-ea217964a1adda03` |
| [improved-chrome-flight-image-2](reader/improved-chrome-flight-image-2.mp4) | failed | revision | 4/4 | pass | — | `run-ded7cbfad13d9290` |
| [improved-chrome-ranges-hybrid-1](reader/improved-chrome-ranges-hybrid-1.mp4) | complete | root | 3/3 | pass | 16.26 s | `run-74e5fc031bbb3482` |
| [improved-chrome-ranges-hybrid-2](reader/improved-chrome-ranges-hybrid-2.mp4) | complete | repeat | 3/3 | pass | — | `run-8283fe9220161f77` |
| [improved-chrome-water-ax-1](reader/improved-chrome-water-ax-1.mp4) | complete | root | 5/5 | pass | 7.16 s | `run-2f0f6d505bc69999` |
| [improved-chrome-water-ax-2](reader/improved-chrome-water-ax-2.mp4) | complete | revision | 5/5 | pass | 15.73 s | `run-421851bb3e17d7a8` |
| [improved-firefox-oranges-hybrid-1](reader/improved-firefox-oranges-hybrid-1.mp4) | complete | root | 3/5 | — | 7.31 s | `run-b2bbea6a676eda3c` |
| [improved-firefox-oranges-hybrid-2](reader/improved-firefox-oranges-hybrid-2.mp4) | complete | repeat | 3/5 | — | — | `run-70a474114a2ad280` |
| [compact-chrome-flight-image-1](reader/compact-chrome-flight-image-1.mp4) | complete | root | 2/4 | — | 17.44 s | `run-8f0bfeb63d08d0d8` |
| [compact-chrome-flight-image-2](reader/compact-chrome-flight-image-2.mp4) | complete | revision | 3/4 | — | 24.10 s | `run-ab10ab431a777e45` |
| [compact-chrome-ranges-hybrid-1](reader/compact-chrome-ranges-hybrid-1.mp4) | complete | root | 3/3 | pass | 11.30 s | `run-ef5a744682a88dfa` |
| [compact-chrome-ranges-hybrid-2](reader/compact-chrome-ranges-hybrid-2.mp4) | complete | repeat | 3/3 | pass | — | `run-d3bd2ed3337e5b09` |
| [compact-chrome-water-ax-1](reader/compact-chrome-water-ax-1.mp4) | complete | root | 5/5 | pass | 22.27 s | `run-eb6e30ea496f37bb` |
| [compact-chrome-water-ax-2](reader/compact-chrome-water-ax-2.mp4) | complete | revision | 5/5 | pass | 12.71 s | `run-fadc07b40f61abb4` |
| [compact-firefox-oranges-hybrid-1](reader/compact-firefox-oranges-hybrid-1.mp4) | complete | root | 5/5 | pass | 10.18 s | `run-00d297c208a38c65` |
| [compact-firefox-oranges-hybrid-2](reader/compact-firefox-oranges-hybrid-2.mp4) | complete | repeat | 5/5 | pass | — | `run-5b1e069e2ba4ff1e` |
| [invariant-chrome-flight-image-1](reader/invariant-chrome-flight-image-1.mp4) | complete | root | 3/4 | — | 22.87 s | `run-3fecf35dc81d2839` |
| [invariant-chrome-flight-image-2](reader/invariant-chrome-flight-image-2.mp4) | complete | revision | 3/4 | — | 29.41 s | `run-96711faabe25daac` |
| [invariant-chrome-ranges-hybrid-1](reader/invariant-chrome-ranges-hybrid-1.mp4) | complete | root | 3/3 | pass | 7.35 s | `run-cc007db3cd03fa66` |
| [invariant-chrome-ranges-hybrid-2](reader/invariant-chrome-ranges-hybrid-2.mp4) | complete | repeat | 3/3 | pass | — | `run-597f4bf78599d2a6` |
| [invariant-chrome-water-ax-1](reader/invariant-chrome-water-ax-1.mp4) | complete | root | 5/5 | pass | 17.01 s | `run-18b3ee964ce1325d` |
| [invariant-chrome-water-ax-2](reader/invariant-chrome-water-ax-2.mp4) | complete | revision | 5/5 | pass | 15.45 s | `run-bc538237a8a99f36` |
| [invariant-firefox-oranges-hybrid-1](reader/invariant-firefox-oranges-hybrid-1.mp4) | complete | root | 5/5 | pass | 12.99 s | `run-5374716e45abaa15` |
| [invariant-firefox-oranges-hybrid-2](reader/invariant-firefox-oranges-hybrid-2.mp4) | complete | revision | 5/5 | pass | 30.21 s | `run-a2fab8a43875f041` |
