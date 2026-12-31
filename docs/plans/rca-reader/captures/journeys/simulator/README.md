# Landscape iPhone journeys

[Press IDs, source hashes, answer checks and published runs](results.json) · [Reader driver](../reader.lua) · [Capture manifest](../../comparison/acquisition.json) · [Sender](../trigger/README.md)

## Python checkpoint

On the latest Reader build in this sample, both views completed and the saved answer was visible in regular chat for all five journeys. Executing the programs revealed two failures across builds.

| Source | Mode | First and second checks on the latest build | Earlier observations |
| --- | --- | --- | --- |
| [Chrome oranges](check-chrome-oranges.mp4) | AX | 5/5, 5/5 | [Blank body](py-chrome-oranges.mp4) despite matching saved text |
| [Firefox oranges](check-firefox-oranges.mp4) | Hybrid | 3/5, 3/5 | [5/5 on the previous run](py-firefox-oranges.mp4). The later BFS stops before counting the last minute. |
| [Chrome flight](py-chrome-flight.mp4) | Hybrid | 4/4, 4/4 | [First run](chrome-flight.mp4) allowed the same coupon twice and passed 1/4. |
| [Firefox flight](py-firefox-flight.mp4) | AX | 4/4, 4/4 | Both views identified the same problem. |
| [Chrome flight](check-chrome-flight.mp4) | Screenshot | 4/4, 4/4 | A fresh revision included both originals. |

The five final pairs passed 40 of 44 individual executions. Four pairs reused an answer on the second press. Repeated outputs count as two observations of the same program. A passing harness verdict means the interaction ran. The separate checks measure correctness. The earlier mixed matrix remains below for diagnosing the notes and TypeScript groups. Those groups still need verification.

## Reproduce

1. Use an isolated landscape iPhone 17 simulator with iOS 27, Expo Go 58.0.7 and the Appium driver. Pair Reader and desktop chat with the same hosted RCA. The simulator used the Mac test deployment and the two MiniMax models from the [pilot](../../comparison/README.md). Each row records the RCA and app revisions separately from the harness checkout.
2. Run `wf ios test reader.lua --driver appium --device "$SIM" --env APP_URL="$LINK" --env out="$OUT" --env entry=return --test-output-dir "$OUT/harness"` with the paired fixture session. Use a fresh output directory and subscribe to `problem.subscribe` before launch.
3. On each ready1 or ready2 file, use the [debug sender](../../../../../../clis/cmla/README.md#replay-one-capture-without-taking-focus) with that mode’s original inputs. Use --new on press one only. Record receipts and deltas. Read problem.get until the receipt is terminal and all levels have settled. Write settled1 or settled2 atomically. Before settled2, write phrase with a task keyword and outcome with chat for a saved answer or empty for a failed answer. The driver records the screen, inspects Sources and opens regular chat when possible.
4. Compare the returned images byte for byte and AX blocks in order. Compare the selected answer with thread.history and the bounded desktop chat projection. Inspect the chat frame independently. Run the [pilot vectors](../../pilot.json) against each first Python block in an isolated runtime. Publish each harness folder with `wf test publish`. The bundles are local. The optional iOS metrics request returned HTTP 400. The reported observation time is an upper bound from the screenshot after settlement.
5. The window and device were recorded separately. For non-redistributable sources the table links to acquisition hashes. Device excerpts mask the problem area and omit source inspection for those cases. Use uncut videos for timing.

The first twelve runs yielded nine matching saved discussions. Long AX messages hid two answers even after scrolling. Collapsing the text by default made both visible while preserving expansion. The two local RCA revision checks cover [question reuse](local-share2-chrome-workers-image-2.mp4) and [scaled inference](local-logical2-firefox-workers-image-2.mp4).

## Run index

| Browser and case | Mode | Source | Reader and chat | Step 1 / 2 | Saved characters | Report |
| --- | --- | --- | --- | --- | ---: | --- |
| Chrome oranges · baseline | ax | [Manifest](../../comparison/acquisition.json) | [Recording](chrome-oranges.mp4) | complete / repeat | 4,059 | `run-d69b72d783e537b3` |
| Chrome flight · baseline | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](chrome-flight.mp4) | complete / repeat | 5,193 | `run-a4cf8d22c2d22d6b` |
| Chrome breaker · baseline | ax | [Window](../../comparison/recordings/set-chrome-breaker.mp4) | [Recording](chrome-breaker.mp4) | complete / repeat | 4,962 | `run-0a5b9b4ab178e165` |
| Chrome expiry · baseline | hybrid | [Window](../../comparison/recordings/set-chrome-expiry.mp4) | [Recording](chrome-expiry.mp4) | complete / repeat | 3,888 | `run-b0e938503923ed5b` |
| Chrome batches · baseline | ax | [Window](../../comparison/recordings/set-chrome-batches.mp4) | [Recording](chrome-batches.mp4) | complete / revised | 6,867 | `run-4e0516302ad5ff4f` |
| Chrome workers · baseline | screenshot | [Manifest](../../comparison/acquisition.json) | [Recording](chrome-workers.mp4) | complete / failed | — | `run-818bd5aa79ad01be` |
| Firefox oranges · baseline | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](firefox-oranges.mp4) | complete / repeat | 3,510 | `run-aa170da31037764c` |
| Firefox flight · baseline | ax | [Manifest](../../comparison/acquisition.json) | [Recording](firefox-flight.mp4) | complete / repeat | 4,476 | `run-f17b7e8e78729f00` |
| Firefox breaker · baseline | ax | [Window](../../comparison/recordings/set-firefox-breaker.mp4) | [Recording](firefox-breaker.mp4) | failed / repeat | — | `run-8cc1904ef8f623a0` |
| Firefox expiry · baseline | ax | [Window](../../comparison/recordings/set-firefox-expiry.mp4) | [Recording](firefox-expiry.mp4) | complete / revised | 6,279 | `run-350092a422b7a894` |
| Firefox batches · baseline | hybrid | [Window](../../comparison/recordings/set-firefox-batches.mp4) | [Recording](firefox-batches.mp4) | complete / repeat | 3,866 | `run-b1cf6d2e82d2340a` |
| Firefox workers · baseline | screenshot | [Manifest](../../comparison/acquisition.json) | [Recording](firefox-workers.mp4) | complete / failed | — | `run-22fcbb86085ae7ee` |
| Chrome workers · shared | screenshot | [Manifest](../../comparison/acquisition.json) | [Recording](replay-chrome-workers.mp4) | failed / revised | 1,774 | `run-8621d721c4e1cd76` |
| Firefox breaker · shared | ax | [Window](../../comparison/recordings/set-firefox-breaker.mp4) | [Recording](replay-firefox-breaker.mp4) | complete / repeat | 5,179 | `run-ef79a2f60cc312a3` |
| Firefox workers · shared | screenshot | [Manifest](../../comparison/acquisition.json) | [Recording](replay-firefox-workers.mp4) | complete / failed | — | `run-8f772783c6271838` |
| Chrome oranges · python | ax | [Manifest](../../comparison/acquisition.json) | [Recording](py-chrome-oranges.mp4) | complete / repeat | 4,080 | `run-44cdf63a7434cb49` |
| Chrome flight · python | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](py-chrome-flight.mp4) | complete / repeat | 4,549 | `run-fdfeeb1ce9e38ff3` |
| Firefox oranges · python | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](py-firefox-oranges.mp4) | complete / repeat | 4,729 | `run-2d2787c65f81f374` |
| Firefox flight · python | ax | [Manifest](../../comparison/acquisition.json) | [Recording](py-firefox-flight.mp4) | complete / repeat | 3,986 | `run-faee236c2bbbe4dd` |
| Chrome oranges · fold | ax | [Manifest](../../comparison/acquisition.json) | [Recording](check-chrome-oranges.mp4) | complete / repeat | 4,536 | `run-c67898850b07b971` |
| Chrome flight · fold | screenshot | [Manifest](../../comparison/acquisition.json) | [Recording](check-chrome-flight.mp4) | complete / revised | 4,387 | `run-1ece11525fe7f7e9` |
| Firefox oranges · fold | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](check-firefox-oranges.mp4) | complete / repeat | 4,358 | `run-5f37f94547d65fa1` |
