# Flight Discount on both Readers

[Press records](flight-release.json) · [Earlier Python comparison](../../quality/matrix.md) · [Automatic recovery trial](../../quality/reliability.md#january-1--what-does-another-15-seconds-buy) · [Design notes](README.md#first-example-and-declared-options)

## What changed

The first hosted iPhone hybrid answer passed the four program checks but its example paid 3 for a trip that costs 2. Halving the first price of 3 rounds down to 1. The connecting flight costs 1. The first failing stage was the generated example. A second defect in validation allowed it through. An example heading inside the source statement hid the actual worked example from the checker.

- [Section boundaries and fare arithmetic](https://github.com/nuesslerm/mobile-learning-app/commit/0d856ad31) fixed that saved response. The local service replay kept the code and sample facts, removed the unsupported assumption and corrected the route without another solver call. [Browser replay](http://127.0.0.1:8894/run-4715cec382c2a8f2/report.html)
- A separate screenshot follow-up repeated the last leg in its drawing. [Route check](https://github.com/nuesslerm/mobile-learning-app/commit/31615d547) corrected only the inconsistent example on replay. The service tests went from a reproducing failure to 171 passes.
- The first screenshot answer also exposed a literal LaTeX arrow command on screen. [Reader rendering](https://github.com/nuesslerm/mobile-learning-app/commit/9a322481e) translates long arrows. [Saved answer in the browser](http://127.0.0.1:8894/run-aa88d01492968cfb/report.html)

## Read the comparison

Each run uses the same two Firefox views of [CSES Flight Discount](https://cses.fi/problemset/task/1195/). The first press starts a new problem. The second adds the rest of the example. The private dashboard links require the test Mac. They include the failed runs.

A time is the end of base generation measured from service acceptance, in seconds. Reuse means routing kept the exact first answer without starting another solver. The observation clock also includes transfer, any higher levels and waiting for the library to settle. On the first new hybrid iPhone press, the base finished in 23.50 s and settlement took 30.35 s. Neither clock measures first paint. The records distinguish harness checkout from deployed service. A local UI change can be present before its commit, or absent from a cached simulator bundle.

| Service | Reader | Input | First (s) | Second (s) | Python checks passed per press, out of 4 | Private recording |
| --- | --- | --- | ---: | ---: | --- | --- |
| 43016214c | ios | hybrid | 17.275 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-c30e8fdcb7ae9fc5) |
| 43016214c | ios | ax | 22.339 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-6136cda522fa68d5) |
| 43016214c | ios | screenshot | 18.13 | 17.14 | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-0fad726bf444aced) |
| 31615d547 | ios | hybrid | 23.501 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-06345c57e0ae53a7) |
| 31615d547 | ios | ax | 9.305 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-ba6d4e5e9c2a2ca6) |
| 31615d547 | ios | screenshot | Deadline | 17.851 | No answer / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-40cbc4f4bcb388fd) |
| 31615d547 | web | hybrid | 17.053 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-c96128d7e4b6bc6e) |
| 31615d547 | web | ax | 10.425 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-4652c17c659efd68) |
| 31615d547 | web | screenshot | 13.364 | 20.886 | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-e0b8f7e9d14aaec6) |
| 04d21c555 | ios | hybrid | 27.808 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-9a3e63bbb38229da) |
| 04d21c555 | ios | ax | 21.196 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-2d7942fd558cd318) |
| 04d21c555 | ios | screenshot | 15.993 | 22.022 | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-33ac0529fe6bbed4) |
| 04d21c555 | web | hybrid | 19.692 | Reused | 4 / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-f913c15ca15c3bc1) |
| 04d21c555 | web | ax | Deadline | 24.594 | No answer / 4 | [Replay](http://127.0.0.1:8894/rca.html#run-d32cbffcb0117b3f) |
| 04d21c555 | web | screenshot | Deadline | Repair deadline | 4 / 3 | [Replay](http://127.0.0.1:8894/rca.html#run-926ac579e3ab6083) |

### What the program checks missed

The first comparison on 31615d547 produced seven fresh answers and four repeats across twelve submissions. The four checks passed on all eleven available programs. On the first iPhone screenshot both models reached the deadline without text. The next view produced a correct result, and all six chats preserved their latest answer.

The [web screenshot answer](http://127.0.0.1:8894/rca.html#run-e0b8f7e9d14aaec6) included a three-flight illustration with prices 5, 7 and 4. It substituted a fare for the starting city in the second drawing. It also spent the coupon on 5, saving only 3. Spending it on 7 saves 4. The displayed sum was arithmetically correct for the wrong choice. The old validator understood only two flights.

The regression first failed on that saved response. The updated checker compares the route, the prices actually paid, and the sum. It looks for the largest saving after rounding and accepts ties. Unrecognized evidence remains unverified. It handles simple illustrated routes with 2 to 16 flights and does not infer a better route through unseen cities. The local service replay used the saved provider output. Only Example changed in substance. The service reordered sections, preserving the original Python and source content. No repair call was necessary.

GPT-6 vision reviewed the saved frames. [First correction](http://127.0.0.1:8894/run-4c77919fe0d696fe/report.html) showed 12 but still squeezed the route into a line of text. [Final rendering](http://127.0.0.1:8894/run-f9d5f05da612e507/report.html) places the four cities on distinct nodes. The middle arrow changes 7 to 3, with 5 + 3 + 4 = 12 directly below. [iPhone replay of the long arrow](http://127.0.0.1:8894/run-31a0ffa88ce9a5ea/report.html) also shows the original price, the floor and the paid total. These are rendering checks, excluded from provider timing.

## Final hosted result

[Service 04d21c555](https://github.com/nuesslerm/mobile-learning-app/commit/04d21c555) · [CI](https://github.com/nuesslerm/mobile-learning-app/actions/runs/53113707787) · [CI bundle](https://github.com/nuesslerm/mobile-learning-app/actions/runs/53113707787/artifacts/18392082818) · [Compare the six journeys](http://127.0.0.1:8894/trends.html?search=04d21c555#results)

The test Mac and a second tailnet node confirmed the release revision. The upgrade preserved 899 answers and the current selection. Nine of twelve presses completed, including three reuses. The hosted solver used its ordinary 30 s limit. The earlier 45 s experiment was local and did not change that policy. All 172 service tests and 152 offline checks passed, including 31 checks for the journeys and reliability experiments. The following counts are limited to one Firefox task. They are too small to rank modes or make a claim about the timeout rate.

- **iPhone 17** completed all six presses. AX and hybrid each reused the first answer. Screenshot generated twice. Every returned program passed all four checks.
- **Web** completed three of six presses. Hybrid completed both with the same program, and the second AX press completed. Both AX solvers reached the first deadline without text. In the first screenshot run Python passed four checks but the walkthrough was unfinished. The second draft treated one-way flights as two-way. The direction check rejected it after 19.33 s and repair ran into the shared deadline. The rejected code failed the fourth check.
- **Persistence** matched the latest answer in all five journeys with a completed response. No completed thread existed for the web screenshot pair. Its bounded chat lookup returned 404. The test recorded the failed state and partial text. Neither submission counts as a success.
- **Explanation review** found a residual error in the first web hybrid answer. The example correctly totals the best route at 2, but the optional comparison adds an extra 1 to the discounted direct flight. That direct flight alone costs 3. This sentence was outside the supported structured route calculation. Passing code does not establish a correct explanation.

The [iPhone screenshot revision](http://127.0.0.1:8894/rca.html#run-33ac0529fe6bbed4) also exposed a literal mapping command in a diagram edge. [Reader 3e3606f9e](https://github.com/nuesslerm/mobile-learning-app/commit/3e3606f9e) maps the short and long forms to ↦. The new test reproduced the error first, then all 76 domain tests passed. [Same answer after the change](http://127.0.0.1:8894/run-65ebe87ab53a84f8/report.html) shows 3↦1. The subsequent browser tests used the updated export. The browser daemon expired between runs. Its failed setup issued no capture. A fresh device paired with the same test server.

## What the camera and text can miss

Chrome and Firefox use hybrid for Capture and New problem unless a saved preference overrides it. The two dedicated shortcuts still select text and window image independently. Hybrid reads both in parallel, waits at most one second from the press and sends once with the usable evidence. A failed target check drops the capture. The [shortcut guide](../../../../../../clis/cmla/README.md) includes the preference and sender tests.

In the [pilot](../../comparison/README.md) AX took 60 ms at the median and one-second hybrid took 126 ms. Acquisition order affected image timings. AX may include a helpful declaration below the fold or duplicate browser text. A screenshot preserves the visible layout but misses text outside the viewport. For this task both Firefox AX journeys reused the earlier answer. A mode can perform differently on a different document or browser. In the [matched Python subset](../../quality/matrix.md) each mode solved 10/12 on first press. Hybrid is the owner's preference.

## How to verify

1. Follow [acquisition](../../comparison/README.md) to identify the two Firefox Flight inputs in the manifest. Use a private test host with the Flash primary and M3 alternate through OpenCode Go, and the normal 30 s limit. Replay the original files locally with the debug CMLA sender. The manifest contains hashes. Reacquiring a page creates a different sample.
2. Follow the [simulator](../simulator/README.md) and [browser](../web/README.md) instructions in that order. Use new IDs and a fresh question per pair. Compare the AX blocks in order and the retrieved PNG bytes against the originals. Check the first solution and revision separately, even on reuse. Match the selected answer with the saved thread and regular chat.
3. Review the split explanation, expand it and [scroll through to the last row](scroll.lua). Compare the example arithmetic against the code and the statement. A passing program alone missed the erroneous discount. On iOS the first screenshot control timed out waiting for a visible formula dialog. Its 14.23 s Appium lookup and the screenshot showed it was open. [Continued from that view](http://127.0.0.1:8894/run-f4afd41424fdfc00/report.html) without another press. The original failed report remains intact.
4. Run the evidence checks from the repository root with `node --experimental-strip-types --test docs/plans/rca-reader/captures/journeys/reader.test.mts docs/plans/rca-reader/captures/quality/reliability.test.mts`. They check the archived results and input identities offline. They do not invoke a provider.

## Source cards

The first two simulator comparisons still used a cached bundle with the old card. The fresh build was checked against the exact saved hybrid answer, without generating again. [iPhone 17](http://127.0.0.1:8894/run-c899859774b10825/report.html) · [iPhone 14 Pro browser viewport](http://127.0.0.1:8894/run-699d6df7533bd3a5/report.html) · [iOS update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/6c82dde5-d65a-42b5-9f16-d424a431d08f)

In both recordings the card identifies Flight Discount once. Show original text reveals the login link, duplicated headings and missing glyph from the browser. The image remains available and the full statement clears the safe area. The iOS reports and recordings are available in the private dashboard. The separate test metrics endpoint returned HTTP 400 for iOS. The report files were checked directly.

The headless journeys verify the sender, deployment and Readers. They cannot verify an installed global shortcut against a foreground window.
