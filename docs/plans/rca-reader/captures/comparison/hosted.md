# B3 · Real sites through hosted RCA

[Per-step results and recordings](hosted.json) · [Executable candidate results](hosted-checks.json) · [Paired inputs and timing controls](README.md) · [Original rubrics](../pilot.json)

**None of the 36 sequences gained a fully correct answer on press two.** The 12 live source sequences each ran in all three modes. AX and hybrid each solved four of 12 within two presses. Screenshot solved three, including none with the latest revision complete and correct after the follow-up. An earlier usable answer is still in history when a revision fails. All 72 submissions received receipts.

| Mode | Presses | Solved on first press | Unsolved after two | Correct latest answer | Median two-press settlement | Reported input tokens | Reported USD | Attempts without full metering |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| AX | 24 | 4 | 8 | 4 | 16.69 s | 71,349 | 0.02811 | 15 of 35 |
| Screenshot | 24 | 3 | 9 | 0 | 60.55 s | 125,533 | 0.04410 | 86 of 116 |
| Hybrid | 24 | 4 | 8 | 4 | 46.18 s | 213,972 | 0.05863 | 49 of 81 |

The cost totals include only reported usage. Missing usage on cancelled and timed-out attempts prevents a full cost comparison.

## What went wrong

1. **RCA deadlines.** Eleven screenshot follow-ups became revisions. All eleven failed before the base answer finished. Routing took 7.58–17.87 seconds, median 11.35, before starting four solution attempts per revision. Nine produced no base delta. Two streamed partial content, but no changed answer appeared in the observed Reader pane. The same deadline affected all three hybrid revisions. Eighteen distinct base generations failed in total. Two more hybrid presses returned an already failed answer. The 72 observation reports passed because the harness could still observe the Reader.
2. **Lost requirements.** In both Google Docs windows AX exposed outline and comment text. The AX and hybrid answers missed the migration request. The screenshot-only answers identified the module option. The Chrome follow-up timed out. Firefox treated the new options and credentials view as a repeat. These are separate capture, interpretation, generation and routing failures.
3. **Wrong output.** A Python generator did not fulfill the TypeScript test request. Some circuit-breaker answers chose the right state variables, but three of four executable candidates failed a delayed timeout and probe check. The cache diagnosis often identified the boundary and deletion. One Firefox answer mistakenly endorsed inclusive validity. A working Python demonstration still misses the TypeScript patch requirement.
4. **Wrong result despite a useful idea.** All six initial flight candidates passed four examples apiece. Five of six grid candidates passed all five checks. Chrome's screenshot-only candidate skipped the final minute on both the illustrated grid and a row with two simultaneous sources. AX and hybrid tied on both algorithm tasks across the two browsers. AX was faster to a correct approach. The stronger coverage of a full document reduced the need for another read of the flight example.

The data supports keeping all three modes available. It is too early to choose the default. The hosted comparison includes service failures and different accessible content. The separate equivalent-information test measures interpretation on the same facts.

## Reproduce and score

- Use the private Mac OrbStack deployment at [2470d79a](https://github.com/nuesslerm/mobile-learning-app/commit/2470d79a101bb0e3a7062a714158a6515e81afa0). Select MiniMax M3.1 Flash with M3 available under the existing routing and fallback rules. Each source pair was replayed through the public desktop socket to a separately paired landscape iPhone 15 Pro web Reader. The source and Reader were on the same Mac. The equivalent control run used an independent local service and executor, overlapping the later live runs. The provider may have been under different load.
- Use the first and second views from `acquisition.json` under `set`. Map screenshot to `image`. Rebuild the [public capture request](../contract/README.md) with the matching desktop metadata, actual channels and unique identities. Use one fresh problem per browser, case and mode. Submit the second with the first receipt as the parent and mode `continue`. Never send the answer checks. Wait for subscription updates until no generation is working. Record the selected answer, sources, higher levels, attempts, exact answer digest and desktop receipt. An identical receipt with no new answer is recorded as a repeat. A repeat can lose meaningful evidence, as happened with the Firefox worker example.
- For each replay, `ms` adds measured acquisition time to elapsed observation time from submission. This models immediate dispatch and zero user time between steps. Actual timestamps for acquisition and replay are separate. The installed shortcut measurement follows in E1. The 125 ms Reader sampling interval and driver overhead make visible times upper bounds. The first changed content excludes the prior answer, activity indicator and window placeholder. `answer` and `code` are the first matching fragments of those sections. They may also occur in a restated question. The useful score requires a task-specific action or diagnosis in the displayed response. A blank time means no qualifying change was observed. No stale answer counts as a new paint.
- Credit the first correct useful idea independently of final success. Look for simultaneous BFS, two-state Dijkstra, opting into modules, tracking a timeout streak and block deadline, correcting expiry or eviction, or a testable iterator condition such as deferred validation or aliasing. Require the displayed passage to carry that idea. Reject a wrong boundary. A test idea still needs a working test suite to pass the task. The first-correct time for a second press includes the previous settlement. Score a full pass against the [pilot requirements](../pilot.json). Include executable behavior, walkthrough and complexity on the algorithms, the full constructor migration in notes, and usable TypeScript and test coverage on the IDE tasks.
- Twenty distinct Python programs ran against 86 vectors in isolated read-only containers with no network. 81 checks passed. Each entry in the checks file contains the exact code, its digest, the invocation to append, stdin, expected last output line and actual verdict. Set `__name__` to `candidate`, append one invocation per fresh Python 3.11 process, and stop after one second. Use an unprivileged user, no mounts, no capabilities, 128 MiB memory and a process limit. The wrapper adapts the function signature and initial state only. Passing behavioral vectors cannot satisfy a different requested language. Remaining responses were assessed against the rubric.
- Each step links a published harness run by ID and has a recording hash. The clips below cover authored exercises. Original third-party material stays private, including a previous screen visible at the start of some clips. Reconstruct those cases using [the live links and view changes](../README.md). Harness success and answer quality are recorded independently.

## Results by exercise

Each cell gives the number of sequences that passed within two presses, the number with a correct useful idea and the median seconds to that idea among successes. There is one sequence per source browser. A dash means no qualifying observation.

| Exercise | AX | Screenshot | Hybrid |
| --- | --- | --- | --- |
| Grid traversal | 2/2 · 2 · 6.46 | 1/2 · 2 · 19.46 | 2/2 · 2 · 19.51 |
| Competitive programming | 2/2 · 2 · 7.48 | 2/2 · 2 · 16.16 | 2/2 · 2 · 9.21 |
| Design notes | 0/2 · 0 · — | 0/2 · 2 · 16.76 | 0/2 · 0 · — |
| Implementation | 0/2 · 2 · 18.26 | 0/2 · 2 · 26.60 | 0/2 · 1 · 28.94 |
| Debugging | 0/2 · 2 · 13.52 | 0/2 · 1 · 16.67 | 0/2 · 2 · 15.16 |
| Test writing | 0/2 · 2 · 9.68 | 0/2 · 2 · 19.30 | 0/2 · 2 · 17.12 |
| All | 4/12 · 10 · 10.79 | 3/12 · 11 · 18.62 | 4/12 · 9 · 15.06 |

## Reader evidence

Links open landscape web Reader recordings. Each row starts a fresh conversation. Time starts at the first modeled press. The last column includes the full wait for both submissions.

| Source | Exercise | Mode | First view | Follow-up | First useful correct idea (s) | Pass on press | Settled (s) |
| --- | --- | --- | --- | --- | ---: | ---: | ---: |
| Chrome | batches | AX | interpretation | [unchanged](reader/m-chrome-batches-ax-2.mp4) | 6.86 | — | 11.23 |
| Chrome | batches | hybrid | [interpretation](reader/m-chrome-batches-hybrid-1.mp4) | [unchanged](reader/m-chrome-batches-hybrid-2.mp4) | 6.99 | — | 39.02 |
| Chrome | batches | screenshot | [interpretation](reader/m-chrome-batches-image-1.mp4) | [generation](reader/m-chrome-batches-image-2.mp4) | 19.19 | — | 60.51 |
| Chrome | breaker | AX | [interpretation](reader/m-chrome-breaker-ax-1.mp4) | [unchanged](reader/m-chrome-breaker-ax-2.mp4) | 19.63 | — | 23.19 |
| Chrome | breaker | hybrid | [generation](reader/m-chrome-breaker-hybrid-1.mp4) | [generation](reader/m-chrome-breaker-hybrid-2.mp4) | 28.94 | — | 60.45 |
| Chrome | breaker | screenshot | [interpretation](reader/m-chrome-breaker-image-1.mp4) | [generation](reader/m-chrome-breaker-image-2.mp4) | 25.32 | — | 60.55 |
| Chrome | expiry | AX | interpretation | [unchanged](reader/m-chrome-expiry-ax-2.mp4) | 14.04 | — | 18.56 |
| Chrome | expiry | hybrid | [interpretation](reader/m-chrome-expiry-hybrid-1.mp4) | [unchanged](reader/m-chrome-expiry-hybrid-2.mp4) | 14.30 | — | 38.62 |
| Chrome | expiry | screenshot | [interpretation](reader/m-chrome-expiry-image-1.mp4) | [generation](reader/m-chrome-expiry-image-2.mp4) | 16.67 | — | 60.54 |
| Chrome | flight | AX | passed | unchanged | 9.07 | 1 | 13.52 |
| Chrome | flight | hybrid | passed | unchanged | 9.69 | 1 | 35.24 |
| Chrome | flight | screenshot | passed | generation | 15.96 | 1 | 60.51 |
| Chrome | oranges | AX | passed | unchanged | 7.21 | 1 | 12.71 |
| Chrome | oranges | hybrid | passed | unchanged | 15.06 | 1 | 43.13 |
| Chrome | oranges | screenshot | interpretation | generation | 22.08 | — | 60.55 |
| Chrome | workers | AX | capture | capture | — | — | 21.66 |
| Chrome | workers | hybrid | interpretation | generation | — | — | 53.93 |
| Chrome | workers | screenshot | partial | generation | 14.91 | — | 58.88 |
| Firefox | batches | AX | interpretation | [unchanged](reader/m-firefox-batches-ax-2.mp4) | 12.51 | — | 14.83 |
| Firefox | batches | hybrid | [generation](reader/m-firefox-batches-hybrid-1.mp4) | [unchanged](reader/m-firefox-batches-hybrid-2.mp4) | 27.24 | — | 49.23 |
| Firefox | batches | screenshot | [interpretation](reader/m-firefox-batches-image-1.mp4) | [generation](reader/m-firefox-batches-image-2.mp4) | 19.40 | — | 60.56 |
| Firefox | breaker | AX | [interpretation](reader/m-firefox-breaker-ax-1.mp4) | [unchanged](reader/m-firefox-breaker-ax-2.mp4) | 16.89 | — | 20.26 |
| Firefox | breaker | hybrid | [generation](reader/m-firefox-breaker-hybrid-1.mp4) | [unchanged](reader/m-firefox-breaker-hybrid-2.mp4) | — | — | 50.34 |
| Firefox | breaker | screenshot | [generation](reader/m-firefox-breaker-image-1.mp4) | [generation](reader/m-firefox-breaker-image-2.mp4) | 27.88 | — | 60.93 |
| Firefox | expiry | AX | interpretation | [interpretation](reader/m-firefox-expiry-ax-2.mp4) | 13.00 | — | 28.11 |
| Firefox | expiry | hybrid | [interpretation](reader/m-firefox-expiry-hybrid-1.mp4) | [unchanged](reader/m-firefox-expiry-hybrid-2.mp4) | 16.01 | — | 38.11 |
| Firefox | expiry | screenshot | [interpretation](reader/m-firefox-expiry-image-1.mp4) | [generation](reader/m-firefox-expiry-image-2.mp4) | — | — | 60.64 |
| Firefox | flight | AX | passed | unchanged | 5.90 | 1 | 10.25 |
| Firefox | flight | hybrid | passed | unchanged | 8.72 | 1 | 31.39 |
| Firefox | flight | screenshot | passed | generation | 16.36 | 1 | 60.58 |
| Firefox | oranges | AX | passed | unchanged | 5.72 | 1 | 13.11 |
| Firefox | oranges | hybrid | passed | unchanged | 23.97 | 1 | 53.01 |
| Firefox | oranges | screenshot | passed | generation | 16.84 | 1 | 60.71 |
| Firefox | workers | AX | capture | capture | — | — | 21.45 |
| Firefox | workers | hybrid | interpretation | generation | — | — | 57.03 |
| Firefox | workers | screenshot | partial | routing | 18.62 | — | 36.09 |
