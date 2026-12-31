# B4 · Reader answers before tuning

[Live corpus and acquisition](README.md) · [Results and report IDs](results.json) · [Candidate programs and checks](programs.json) · [Pilot results](../comparison/hosted.md) · [Separate matched controls](../comparison/local.md)

**AX solved 16 of 40 sequences, including all 16 algorithm tasks.** Hybrid saved a press on one task, but never solved a task that AX missed. Only five of the fourteen screenshot successes were still correct at the end. No mode met the final requirements on the design notes or TypeScript work. Keep all three available and defer the default until the installed journeys and regression comparison.

## What reached the learner

Each mode used 40 first presses and 40 follow-ups. A solution counts once if either press passed. The latest column scores the answer selected after press two, including an earlier answer retained on a repeat.

| Mode | First press | Only on second | Unsolved | Latest passes | Median time through both | Reported input tokens | Reported USD | Attempts missing full usage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| AX | 15 | 1 | 24 | 16 | 15.87 s | 277,440 | 0.09978 | 48/116 |
| Screenshot | 13 | 1 | 26 | 5 | 60.61 s | 421,451 | 0.14737 | 259/364 |
| Hybrid | 14 | 0 | 26 | 14 | 41.22 s | 754,318 | 0.21183 | 159/269 |

Missing usage on cancelled or expired attempts limits cost comparisons. Calls include routing, retries and higher levels. One sequence per mode and browser gives a paired observation, with no estimate of provider variance.

- **Where the extra input paid off.** On Chrome `water`, hybrid supplied the linear solution on press one. AX passed the small vectors but scanned both sides of every bar in quadratic time. Both single channels needed the revision. Hybrid delivered the useful idea 5.92 seconds earlier than AX and 44.12 seconds earlier than screenshot.
- **Wins and losses.** Hybrid beat screenshot on Chrome `oranges` and `substring`, lost on `product` and `ranges`, and tied on 36. It tied AX on 38 and lost the same two. The hybrid product attempt expired and the repeat preserved the failure. The ranges solution omitted the sys import. On Chrome `dice` all three solved in one press. Hybrid's idea arrived 1.14 seconds before AX. On Chrome `oranges`, AX solved in one press and its idea arrived 7.85 seconds before hybrid.
- **Failure after new evidence.** RCA classified 34 screenshot follow-ups as revisions. Only one finished. Ten of ten hybrid revisions and two of ten AX revisions failed. The rest returned the earlier receipt. A repeat can discard new information. Chrome `storage` lost compatibility and visibility details on the hybrid follow-up. Returning the previous ID and zero new deltas therefore prove routing behavior alone.
- **What the model saw.** On Google Docs, accessibility often exposed comments or an outline. Only screenshots gave useful guidance on the pilot worker migration. No mode delivered the full migration or a satisfactory answer on the other proposals.
- **What the model wrote.** All 26 completed, newly generated answers on the additional IDE cases used Python. The two TypeScript attempts on `retry` failed to finish. A correct diagnosis of the inclusive cursor boundary or an asynchronous design idea can help, but the learner still needs a working TypeScript change or tests.

## Compare by category

Each cell gives **full passes / sequences · sequences with a correct useful idea · median seconds to that idea** among observations with one. A dash means no qualifying observation. Compare full passes first, then time to the idea and number of presses. Completion and metered usage are secondary.

AX led LeetCode and tied screenshot for competitive correctness with a faster median. For notes, screenshots gave the only usable ideas. Implementation ideas appeared most often and fastest with AX. Both AX and hybrid identified debugging steps in all six cases, with medians only 0.31 seconds apart. AX was fastest on the test suggestions it supplied. Hybrid covered one more test case. None of those partial results establishes a winner on complete IDE or notes answers.

### Combined

| Category | AX | Screenshot | Hybrid |
| --- | ---: | ---: | ---: |
| LeetCode | 10/10 · 10 · 5.92 | 8/10 · 9 · 18.61 | 9/10 · 9 · 14.47 |
| Competitive | 6/6 · 6 · 8.07 | 6/6 · 6 · 11.23 | 5/6 · 6 · 12.87 |
| Google Docs | 0/7 · 0 · — | 0/7 · 2 · 16.76 | 0/7 · 0 · — |
| Implementation | 0/6 · 6 · 20.89 | 0/6 · 4 · 23.58 | 0/6 · 3 · 28.94 |
| Debugging | 0/6 · 6 · 13.52 | 0/6 · 4 · 22.22 | 0/6 · 6 · 13.83 |
| Writing tests | 0/5 · 3 · 12.28 | 0/5 · 2 · 19.30 | 0/5 · 4 · 24.14 |
| All | 16/40 · 31 · 10.96 | 14/40 · 27 · 18.62 | 14/40 · 28 · 14.76 |

### Chrome

| Category | AX | Screenshot | Hybrid |
| --- | ---: | ---: | ---: |
| LeetCode | 8/8 · 8 · 6.61 | 6/8 · 7 · 18.84 | 7/8 · 7 · 12.53 |
| Competitive | 5/5 · 5 · 8.69 | 5/5 · 5 · 10.50 | 4/5 · 5 · 16.05 |
| Google Docs | 0/5 · 0 · — | 0/5 · 1 · 14.91 | 0/5 · 0 · — |
| Implementation | 0/4 · 4 · 20.89 | 0/4 · 2 · 23.58 | 0/4 · 2 · 20.95 |
| Debugging | 0/4 · 4 · 14.10 | 0/4 · 3 · 22.93 | 0/4 · 4 · 13.83 |
| Writing tests | 0/4 · 2 · 9.57 | 0/4 · 1 · 19.19 | 0/4 · 3 · 21.04 |
| All | 13/30 · 23 · 9.07 | 11/30 · 19 · 18.61 | 11/30 · 21 · 14.30 |

### Firefox

| Category | AX | Screenshot | Hybrid |
| --- | ---: | ---: | ---: |
| LeetCode | 2/2 · 2 · 5.77 | 2/2 · 2 · 15.03 | 2/2 · 2 · 19.55 |
| Competitive | 1/1 · 1 · 5.90 | 1/1 · 1 · 16.36 | 1/1 · 1 · 8.72 |
| Google Docs | 0/2 · 0 · — | 0/2 · 1 · 18.62 | 0/2 · 0 · — |
| Implementation | 0/2 · 2 · 20.97 | 0/2 · 2 · 24.53 | 0/2 · 1 · 30.11 |
| Debugging | 0/2 · 2 · 12.96 | 0/2 · 1 · 21.50 | 0/2 · 2 · 13.89 |
| Writing tests | 0/1 · 1 · 12.51 | 0/1 · 1 · 19.40 | 0/1 · 1 · 27.24 |
| All | 3/10 · 8 · 12.71 | 3/10 · 8 · 19.01 | 3/10 · 7 · 16.01 |

## Reproduce the comparison

1. Use [the unchanged RCA revision](https://github.com/nuesslerm/mobile-learning-app/commit/2470d79a101bb0e3a7062a714158a6515e81afa0) with [the pinned executor](https://github.com/nuesslerm/mobile-learning-app/commit/31d491b8cb06f118b98c9c35449935bdde4a49fb), MiniMax M3.1 Flash and M3 under the existing selection and fallback rules. The two independent services each ran one sequence at a time, sometimes concurrently. The hosted OrbStack service supplied 72 pilot and 84 expansion samples. The local service supplied the other 84. Each trio used the same target. In the expansion, h and t identify hosted runs, l and d local ones.
2. Follow [the acquisition steps](README.md) for all 30 Chrome and ten Firefox live cases. Use the same ordered pair in three fresh conversations with distinct capture IDs. Follow [the public submission procedure](../comparison/hosted.md#reproduce-and-score) with the original AX blocks, PNG or both. Use the first receipt as the parent for the second capture. The label `image` identifies screenshot mode. Read back the source metadata and exact image bytes where present. Repeated receipts refer to the earlier source.
3. Observe a landscape iPhone 15 Pro web export through each headless browser harness. Record the new visible content, the first useful passage and the first correct useful passage separately. Match a distinctive part of the task-specific idea in the displayed explanation, excluding text already present before submission. A heading or restatement earns no credit. For instance, count either right-first depth-first search or the last node at each level on `tree`. Sampled paint times are upper bounds and can follow the final service event. Use native request readiness plus elapsed replay time. Add the entire first settlement for a second-press idea. These times omit human scrolling and the delay between recording and replay. The installed shortcut journeys measure the continuous path separately.
4. Apply the [task facts and acceptance checks](cases.json) and [pilot rubrics](../pilot.json). Require the correct behavior, example, walkthrough and feasible complexity for the algorithms. Run the exact Python program and each listed invocation in a fresh isolated Python process with a one-second limit, no network and a read-only container. Set `__name__` to `candidate`, supply the listed input and compare whitespace-normalized output. Across the expansion including preflight, 243 of 258 checks passed on 68 distinct programs. The [pilot checks](../comparison/hosted-checks.json) are separate. A green harness report verifies the observation, independently of the answer score.
5. Join the 168 real expansion rows in [samples](results.json) with the 72 [pilot samples](../comparison/hosted.json) by tag prefix to reconstruct the 120 scored sequences. Use acquisition ID for the per-channel sizes and timings in each corpus. See `pairs` for hybrid differences against each single mode, with positive values indicating a gain. The [offline checks](results.test.mts) verify identity, recording digests, source readback, repeat handling, programs and score denominators.

The six local control pages contribute **zero** live cases. Five additional Chrome preflight pairs (30 submissions) have a clock through file write in place of request readiness. They remain in `samples` and `preflight`, outside all reported mode totals. They include a screenshot solution for `projects` that used the right scheduling idea but parsed the wrong triple order and failed all three checks.

## Expanded Reader recordings

These clips cover the authored tasks. Where the first frame might include a previous third-party task, only the follow-up clip is published. The result file includes the recording hashes and report IDs for all observations.

| Source | Task | Mode | First press | Second press |
| --- | --- | --- | --- | --- |
| chrome | bucket | ax | [interpretation](reader/d-chrome-bucket-ax-1.mp4) | [unchanged](reader/d-chrome-bucket-ax-2.mp4) |
| chrome | bucket | hybrid | [generation](reader/d-chrome-bucket-hybrid-1.mp4) | [generation](reader/d-chrome-bucket-hybrid-2.mp4) |
| chrome | bucket | screenshot | [interpretation](reader/d-chrome-bucket-image-1.mp4) | [generation](reader/d-chrome-bucket-image-2.mp4) |
| chrome | cart | ax | [interpretation](reader/d-chrome-cart-ax-1.mp4) | [unchanged](reader/d-chrome-cart-ax-2.mp4) |
| chrome | cart | hybrid | [generation](reader/d-chrome-cart-hybrid-1.mp4) | [unchanged](reader/d-chrome-cart-hybrid-2.mp4) |
| chrome | cart | screenshot | [interpretation](reader/d-chrome-cart-image-1.mp4) | [generation](reader/d-chrome-cart-image-2.mp4) |
| chrome | chunks | ax | [interpretation](reader/d-chrome-chunks-ax-1.mp4) | [unchanged](reader/d-chrome-chunks-ax-2.mp4) |
| chrome | chunks | hybrid | [interpretation](reader/d-chrome-chunks-hybrid-1.mp4) | [unchanged](reader/d-chrome-chunks-hybrid-2.mp4) |
| chrome | chunks | screenshot | [interpretation](reader/d-chrome-chunks-image-1.mp4) | [generation](reader/d-chrome-chunks-image-2.mp4) |
| chrome | join | ax | interpretation | [unchanged](reader/d-chrome-join-ax-2.mp4) |
| chrome | join | hybrid | [generation](reader/d-chrome-join-hybrid-1.mp4) | [unchanged](reader/d-chrome-join-hybrid-2.mp4) |
| chrome | join | screenshot | [generation](reader/d-chrome-join-image-1.mp4) | [generation](reader/d-chrome-join-image-2.mp4) |
| chrome | pool | ax | [interpretation](reader/d-chrome-pool-ax-1.mp4) | [unchanged](reader/d-chrome-pool-ax-2.mp4) |
| chrome | pool | hybrid | [interpretation](reader/d-chrome-pool-hybrid-1.mp4) | [unchanged](reader/d-chrome-pool-hybrid-2.mp4) |
| chrome | pool | screenshot | interpretation | [generation](reader/d-chrome-pool-image-2.mp4) |
| firefox | join | ax | interpretation | [interpretation](reader/d-firefox-join-ax-2.mp4) |
| firefox | join | hybrid | [generation](reader/d-firefox-join-hybrid-1.mp4) | [unchanged](reader/d-firefox-join-hybrid-2.mp4) |
| firefox | join | screenshot | [interpretation](reader/d-firefox-join-image-1.mp4) | [generation](reader/d-firefox-join-image-2.mp4) |
| firefox | page | ax | [interpretation](reader/d-firefox-page-ax-1.mp4) | [unchanged](reader/d-firefox-page-ax-2.mp4) |
| firefox | page | hybrid | [interpretation](reader/d-firefox-page-hybrid-1.mp4) | [generation](reader/d-firefox-page-hybrid-2.mp4) |
| firefox | page | screenshot | [interpretation](reader/d-firefox-page-image-1.mp4) | [generation](reader/d-firefox-page-image-2.mp4) |
| chrome | ledger | ax | [interpretation](reader/t-chrome-ledger-ax-1.mp4) | [generation](reader/t-chrome-ledger-ax-2.mp4) |
| chrome | ledger | hybrid | [interpretation](reader/t-chrome-ledger-hybrid-1.mp4) | [unchanged](reader/t-chrome-ledger-hybrid-2.mp4) |
| chrome | ledger | screenshot | [interpretation](reader/t-chrome-ledger-image-1.mp4) | [generation](reader/t-chrome-ledger-image-2.mp4) |
| chrome | page | ax | [interpretation](reader/t-chrome-page-ax-1.mp4) | [unchanged](reader/t-chrome-page-ax-2.mp4) |
| chrome | page | hybrid | [interpretation](reader/t-chrome-page-hybrid-1.mp4) | [unchanged](reader/t-chrome-page-hybrid-2.mp4) |
| chrome | page | screenshot | [generation](reader/t-chrome-page-image-1.mp4) | [generation](reader/t-chrome-page-image-2.mp4) |
| chrome | plan | ax | generation | [interpretation](reader/t-chrome-plan-ax-2.mp4) |
| chrome | plan | hybrid | [interpretation](reader/t-chrome-plan-hybrid-1.mp4) | [generation](reader/t-chrome-plan-hybrid-2.mp4) |
| chrome | plan | screenshot | [generation](reader/t-chrome-plan-image-1.mp4) | [generation](reader/t-chrome-plan-image-2.mp4) |
| chrome | retry | ax | [interpretation](reader/t-chrome-retry-ax-1.mp4) | [generation](reader/t-chrome-retry-ax-2.mp4) |
| chrome | retry | hybrid | [generation](reader/t-chrome-retry-hybrid-1.mp4) | [unchanged](reader/t-chrome-retry-hybrid-2.mp4) |
| chrome | retry | screenshot | [interpretation](reader/t-chrome-retry-image-1.mp4) | [generation](reader/t-chrome-retry-image-2.mp4) |
