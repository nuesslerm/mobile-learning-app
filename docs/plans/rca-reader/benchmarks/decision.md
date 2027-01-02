# Reader pipeline decision

## Live configuration from 2 January 2027

The product owner selected Claude Opus 5.6 at medium effort for all Reader tasks, replacing Sonnet 5.5. RCA runs one combined answer per request through the Claude subscription on the workspace executor. Questions, revisions, other solution levels, retries and repairs use the same provider. No backup model races it. The existing Reader prompt, streaming parser and 30-second live deadline stay in place. The app displays the service revision and route returned by `/health`. It never chooses a provider.

## Quick comparison on 2 January

One text-only Reader prompt asked each model at medium effort to traverse a rectangular grid in a clockwise spiral without modifying it. All three returned every required section and passed the same 405 Python checks. Opus explicitly showed both input rows before tracing the traversal. Sonnet 5.6 combined the last edge with the center, and Sonnet 5.5 omitted the starting grid.

| Confirmed model | Provider API time | Output tokens |
| --- | ---: | ---: |
| Opus 5.6 | 9.835 s | 1,163 |
| Sonnet 5.5 | 11.027 s | 1,684 |
| Sonnet 5.6 | 11.708 s | 1,714 |

These are single Claude API measurements through RCA. Host load exceeded the local timing threshold. The comparison establishes availability and correctness on this task only. The earlier benchmark below did not include either 5.6 model.

## Original benchmark conclusion

The results below describe the frozen benchmark before the owner decision. Its missing timings and failed beginner review remain open evidence gaps.

**Retain the current MiniMax configuration on dev.** The frozen Sonnet candidate was the strongest choice for the two unseen programming problems. Its failed beginner review and two missing incumbent timings block the switch. Retention follows the evidence requirements. The incumbent also failed both initial submissions.

[History](https://ch-hg4fr66cj4.taila61461.ts.net:8898/trends.html#history) · [Three comparisons and recordings](held.md) · [Structured results](held.json) · [Usage and service events](decision.json) · [Decision replay](confirmation.cast) · [Restart checks](rollback.cast)

## What ran in the comparison

Keep the [deployed configuration](window.json) and [existing Reader instructions](https://github.com/nuesslerm/mobile-learning-app/blob/04d21c5556e10f71cd0b66cef61421b07092b13a/backend/remote-chat-agent/service-core/src/domain/problem.rs). All four tasks use OpenCode with MiniMax M3.1 Flash at low effort. The service requests no special speed tier. M3 can race after five seconds without a winner or after failure. M3 uses provider default effort except the backup design solution, which requests none. A single winning generation streams code and explanation together. Keep the 30-second application deadline.

|Task|Current output|Candidate held back|
|---|---|---|
|Algorithm|Working Python and an illustrated explanation|Sonnet medium missed the reasoning for the depot restart.|
|Implementation and debugging|Preserve the API, constraints and prior revision|Sonnet medium passed both depth submissions. They represent one family.|
|Test writing|Executable Python assertions and an example|Sol low beat the alternative that displayed pseudocode. No unseen test family confirmed the choice.|
|Design|Model declarations and relationships|Sol low handled revisions, but the first design grade was disputed and no independent family confirmed transfer.|

Keep hybrid accessibility text and screenshot evidence, prior sources and answer context. Existing follow-up classification distinguishes new requests from evidence and repeats. Explicit revisions use the selected parent. No new category router was proven. Higher optimization levels can run separately. Local section parsing, source handling, rendering and validation need no additional model. Keep existing conditional section repair within the application deadline. Do not add a separate consistency call, independent parallel explanation, sequential rewrite, or new teaching prompt. The [matched comparison](campaign.md) documents missed conflicts, the failed sequential fix and the loss of three visual passes on new tuning families.

## Confidence and cost

The [freeze](finalist.md) preceded disclosure of both holdouts. Sonnet delivered three structurally valid answers and passed 16 executable checks. Two of three explanations passed. With three steps, approximate Wilson 95% intervals are 44–100% for three passes and 21–94% for two. The two depth steps share a problem. The sample cannot demonstrate any population target.

Sonnet medians were 4.136 seconds to parsed code and 8.234 seconds to completion. The nearest-rank p95 was 9.284 seconds. The only completed incumbent answer took 28.961 seconds. The calculation excludes timeouts from completed answers and refuses an incomplete comparison. Run `wf rca experiment confirm docs/plans/rca-reader/benchmarks/held.json` to reproduce the retention decision without dispatch.

The ledger closed at 60 charged attempts. The original 41 and the 15 held-out attempts left four places for a native service check. That check dispatched three prompts. The primary session failed before the fourth prompt could be dispatched, so its slot was charged during reconciliation. All dispatched calls were reserved before forwarding. Total reported usage was 1,177,360 tokens. Ten attempts lacked token counts. Claude did not report subscription headroom. The fixed cap held, but the 40% reserve could only be checked for Codex.

## Service checks and rollback

1. Preserve the running test service. Read its health revision, image IDs, model environment and home mount. Recreate an isolated copy using the service and executor image digests in [the evidence](decision.json), an isolated credential and a writable snapshot mounted at `/workspace/home`. Never attach two writers to one data directory.
2. On the Mac test host the copy used the deployed service and executor images and model settings. The original isolated comparison had omitted the mount. Its first cold boot stored the state in the container root home. Restarting switched to the agent home and returned 401 for the original pairing. Recovering the copy's original state under the proper home restored the pairing and all nine records. A second restart with the mount retained all nine answers and selection. The hosted follow-up streamed 21 answer deltas, used both inputs, and completed before the other levels expired. The shared instance was never restarted.
3. Build the [native service revision](https://github.com/nuesslerm/mobile-learning-app/commit/b0cd0e15e) with the same model variables. Use a private state directory and a separate executor. A text request streamed 17 deltas including Python before the deadline. The revision carried both instructions. The Flash session failed to open and M3 reached the deadline without text. Both are failed application outcomes, excluded from the three confirmation pairs. No retry was issued.
4. To roll back, restore the pinned image and model variables or the previous local binary, use the same persistent home, then reconnect and read the complete library. Compare the selected ID, status, text, sources and parent for every answer. A native restart restored both records and selection. Both first restores changed the event sequence by one. Reconnect from a fresh snapshot. No production model configuration changed.

## Separate rendering repair

The saved follow-up exposed a LaTeX typewriter command in the second trace. [This later display change](https://github.com/nuesslerm/mobile-learning-app/commit/b753b2812) renders its contents as ordinary symbols. The regression test failed before the change and all 14 presentation tests passed afterward. The [corrected phone replay](brackets.mp4) is ungraded. The previous control fullscreen frame remained byte-identical. The browser reports are run-64f2f483d57796b7 and run-f86e890798253a4c. Original grades, recordings and the frozen registration remain unchanged. A new experiment needs a new registration and unseen confirmation problems.

The [native replay](brackets-ios.mp4) confirms the same saved follow-up on an iPhone 17 simulator running iOS 27. The [Reader journey](../experiments/answer.lua) passed in 76.7 seconds (report `run-4918aecac54d3b83`). The explanation scrolls to the final line, and the formula detail defines each symbol. The [fullscreen capture](brackets-ios-fullscreen.png) preserves the expanded view skipped by the simulator video. With a limit of two, `(())` peaks at two and `((()))` reaches three and returns −1. This was a rendering check with no new inference or grading.
