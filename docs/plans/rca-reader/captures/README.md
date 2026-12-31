# Browser capture pilot

[Issue 143](https://github.com/nuesslerm/mobile-learning-app/issues/143) · [Input manifest and scoring rubric](pilot.json) · [Preflight results](preflight/report.json)

[Native Chrome and Firefox recordings, images and installed shortcut result](native/README.md)

## Browser default

On December 31 the owner chose hybrid for Capture and New problem in Chrome and Firefox. CMLA reads accessibility text and the window image concurrently and sends one request with the available evidence. The one-second deadline stays in place. An explicit selection takes precedence. See the [shortcut guide](../../../../clis/cmla/README.md).

The [expanded baseline](expanded/results.md) favored AX. In the [Python retest](quality/matrix.md), the three modes each solved 10 of 12 matched cases on the first press. Hybrid keeps both kinds of context available. The comparison established no consistent accuracy advantage for hybrid.

## B1 source preparation

Use the same six live pages in ordinary Chrome and Firefox. The first three use public third-party content. The other three use our own exercises in the real TypeScript Playground, including its editor, compiled output, toolbars and cookie banner. No local page counts toward this pilot.

| Case | Open | Reveal in the same window |
| --- | --- | --- |
| oranges | [LeetCode 994](https://leetcode.com/problems/rotting-oranges/description/) | Scroll only the problem pane from the diagram to the remaining examples and constraints. |
| flight | [CSES Flight Discount](https://cses.fi/problemset/task/1195/) | Scroll to the bottom of the example. Record which limits were already legible. |
| workers | [Shared worker design notes](https://docs.google.com/document/d/1sSdYdSOLd5zvnNGeVNlBqfTZs_VRPIrrigV3SlMnWjg/edit) | Use the outline to reach “How to use module Shared Workers”, then scroll until the options and credentials span the page break. Stay read-only. |
| breaker | [Implementation task](problems/breaker.ts.txt) | Scroll to the review notes and timed probe sequence. [Recording](preflight/breaker.mp4) |
| expiry | [Debugging task](problems/expiry.ts.txt) | Reveal the two failures, zero TTL and overwrite example. [Recording](preflight/expiry.mp4) |
| batches | [Test-writing task](problems/batches.ts.txt) | Reveal the surviving mutations and the iterator guard. [Recording](preflight/batches.mp4) |

For each case open the full `url` from the manifest in a fresh window with a clean profile. Use 100% browser zoom. Check the first line against the selected exercise. Changing only the URL fragment in an open Playground can leave the old buffer on screen. If the editor link changes, paste the exact source into a fresh [Playground](https://www.typescriptlang.org/play/?target=9) and verify its hash. Do not send the manifest, checks or expected answers to RCA.

## Native capture requirements

Use a **1512 × 950 point outer window** on a small MacBook Pro layout, allowing 32 points for the menu bar in a 1512 × 982 area. Keep the browser toolbar. Record actual window bounds, browser version, display scale and PNG dimensions. Require 2× and 3024 × 1900 pixels without a shadow. Never resize a larger capture to fit. Save each window image as `<browser>/<case>/1.png` then `2.png`. Read the new facts in the actual images before accepting a sequence. A different hash alone cannot tell a changed constraint from a moving cursor.

Start a separate conversation for each browser and case. The second capture adds evidence to that question. Use the per-step facts and answer checks, then the case's final rubric and vectors. Keep third-party pages with personal or restricted content out of the published files. Reproduce them using the links and actions above. Save permitted exercise images and hashes separately from any recordings with harness annotations.

The installed CMLA 0.1.0 build 1 executable matches the workspace build (SHA-256 `b400d5423c4a8f4993b92701ad8ba9cea1095fee17660b7d0a10cc280404a2fe`). Inspection found the existing ⌃⌥⌘S path captures the main display and runs OCR. AX was off and the destination unset, so the clipboard fallback applies. Run that baseline only with controlled material on the entire display. The [installed test](native/README.md) reached a Vision error before the clipboard fallback. Reader replay is a separate step.

## Source checks

On December 31 the desktop browser harness rendered **five of six** follow-up views in headless Chromium. LeetCode showed a verification page. The ordinary browser loaded the statement during setup. The recordings above show the three authored tasks. Their 1464 × 964 harness frames and gesture overlays are excluded from native evidence. No capture mode or Reader was involved. The [report](preflight/report.json) records all 11 published harness runs, including rejected views. Times measure the browser test only.

Run `node --test docs/plans/rca-reader/captures/pilot.test.mts` with Node 22.22 to validate the manifest, source hashes, nine small algorithm examples and the IDE checks. Set `B1_WINDOWS` to the input directory to also check all 24 native PNG headers and reject identical pairs.

The [IDE controls](checks/controls.json) apply ordered edits to local copies of the original exercises. Each run appends the matching checks to the edited source in a fresh Node process. For the test-writing case the checks are an example suite. Evaluate a submitted suite separately against the original generator and each of the three mutations. Keep the entire checks directory out of capture inputs.

| Exercise | Local reference | Expected failures observed |
| --- | --- | --- |
| [Breaker](checks/breaker.ts.txt) | Correct cooldown and probe pass | Unimplemented call and reopening one second early |
| [Expiry](checks/expiry.ts.txt) | Expiry with eviction passes | Original comparison and boundary-only fix |
| [Batches](checks/batches.ts.txt) | Supplied generator passes | Eager iteration, shared array, fractional size |

All ten controls produced their expected outcomes. A negative case must reach the named assertion. A compilation error or timeout fails the check. These results validate the tests themselves. RCA responses are scored during replay.

To reproduce an editor preflight from the repository root, use a fresh device name for each exercise. The [flow](editor.lua) checks the source pane separately from the generated JavaScript. Review the final frame as well.

```sh
base=docs/plans/rca-reader/captures
task=breaker  # or expiry or batches
device="b1-$task-$$"
out="$PWD/.context/tmp/$device"
mkdir -p "$out"
item=$(jq -c --arg id "$task" '.cases[] | select(.id == $id)' "$base/pilot.json")
wf browser start-device --device "$device" --screen-size desktop --plain --headless --mute-audio
trap 'wf browser stop-device --device "$device"' EXIT
wf browser test "$base/editor.lua" --device "$device" --reuse-device --test-output-dir "$out" \
  --env case="$task" --env out="$out" --env url="$(echo "$item" | jq -r .url)" \
  --env start="$(echo "$item" | jq -r .preflight.start)" --env finish="$(echo "$item" | jq -r .preflight.finish)"
wf test publish "$out" --out "$PWD/.context/tmp/b1-bundles"
```
