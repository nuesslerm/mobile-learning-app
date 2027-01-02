# B3 · Comparing browser capture modes

[Matched Reader results](local.md) · [Per-step measurements](local.json) · [Code checks](local-checks.json) · [Source readback](local-readback.json)

[Hosted Reader results](hosted.md) · [Per-step measurements](hosted.json) · [Code checks](hosted-checks.json)

[Acquisition traces and paired inputs](acquisition.json) · [Executable checks](acquisition.test.mts) · [Live-site instructions](../README.md) · [Matched controls](controls/index.html)

## What reached the sender

On macOS 27.2.1 the six live pages in [the pilot](../pilot.json) gave 24 distinct views across Chrome 159.0.8154.113 and Firefox 162.0.2. Each browser had its own test profile. The window measured 1512 × 950 points on the built-in display. The screenshots are 3024 × 1900. Accessibility and Screen Recording were granted. CMLA's Swift acquisition engine read each view separately in each mode. These samples end at request readiness. Installed shortcut results and full Reader latency require separate measurements.

| Live view | Ready | Median ms | Longest ms |
| --- | ---: | ---: | ---: |
| Document AX | 24/24 | 60.0 | 90.5 |
| Screenshot | 24/24 | 182.9 | 214.4 |
| Hybrid, 1000 ms | 24/24 both | 125.6 | 188.6 |
| Hybrid, 250 ms | 24/24 both | 124.1 | 132.5 |

**The ordering matters.** Screenshot often started ScreenCaptureKit for the process. On the same [Chrome](recordings/order-chrome.mp4) and [Firefox](recordings/order-firefox.mp4) editor, eight fresh processes per browser rotated all four modes. Each occupied each position twice. The median for screenshot was 143.9 ms and hybrid was 143.1 ms. The first image read in a process took a median 202.2 ms for screenshot and 203.1 ms for hybrid. Subsequent reads took 142.2 ms and 137.8 ms. Results include concurrent window recording. Treat sub-frame differences cautiously.

The 250 ms trial delivered both channels in all 16 rotations. One longer-budget hybrid took 256.6 ms, so the short budget could have dropped evidence in that trial. No natural case demonstrated a saved press from waiting longer. Across the 24 live pairs the AX digests agreed at both budgets in 23. On Firefox the LeetCode page updated while scrolling. Do not equate any change of digest with a task contradiction. The [controlled disagreement](../reconciliation/README.md) and [real partial delivery](../installed/README.md) are separate from these counts.

## Evidence by case

| Real page | Chrome | Firefox |
| --- | --- | --- |
| [Rotting Oranges](https://leetcode.com/problems/rotting-oranges/description/) | Reconstruct | Reconstruct |
| [Flight Discount](https://cses.fi/problemset/task/1195/) | Reconstruct | Reconstruct |
| [Worker design notes](https://docs.google.com/document/d/1sSdYdSOLd5zvnNGeVNlBqfTZs_VRPIrrigV3SlMnWjg/edit) | Reconstruct | Reconstruct |
| TypeScript Playground, implementation | [Breaker](recordings/set-chrome-breaker.mp4) | [Breaker](recordings/set-firefox-breaker.mp4) |
| TypeScript Playground, debugging | [Expiry](recordings/set-chrome-expiry.mp4) | [Expiry](recordings/set-firefox-expiry.mp4) |
| TypeScript Playground, tests | [Batches](recordings/set-chrome-batches.mp4) | [Batches](recordings/set-firefox-batches.mp4) |

The manifest's `set` lists each original view, `compare` holds the viewport regression and `equal` contains parallel controls. Every trial includes a unique capture ID, epoch milliseconds, timings in microseconds from the press, actual channels and input hashes. A payload size is the UTF-8 size of the compact submission before assigning a replay parent. AX hashes use pretty-printed JSON with sorted object keys, a final newline and unescaped Unicode. PNG hashes cover the original bytes. Use the paired `file` paths for the authored replays. Separate timing probes retain their hashes. Reconstruct restricted sources from the linked live pages using the [pilot actions](../README.md), keeping page contents and recordings private. The IDE exercises can be recreated in either browser by loading the [authored TypeScript](../problems) in the Playground.

## Checking that the information matches

A visible-only read can still miss a fact. The first pass on Chrome returned no text for Flight Discount. Chrome reported a zero-length character range on static labels. Using a whole static label only when its bounds sit strictly inside the viewport recovered 109 blocks on the first view and 104 on the second. A two-pixel strip at the bottom had exposed the entire multiline example in an intermediate build. With the strict check the sample is absent before scrolling and present afterward. Editable fields still require a usable text range. The full-document path is unchanged.

A scrolled Monaco editor can expose the same initial input buffer both times. It may also expose text from the compiled JavaScript pane. The Google Docs outline and comments do not cover the canvas contents. Superscripts in the flight limits flatten to separate digits. Keep these live cases in the real-use denominator. Scoring them as equivalent would confuse capture loss with reasoning quality.

The [later-detail checks](facts.json) look up three specific facts per exercise in each full AX document. They concatenate the blocks in order, normalize Unicode with NFKC, fold case and ignore whitespace. In **both browsers**, AX alone and both hybrid budgets returned all three details in the first view for five exercises. These included the later flight example, cache failure messages, breaker timing requirements and surviving test mutations. All three details remained available after scrolling. The Docs notes returned none of the options dictionary, credentials and default origin markers, even on the second view. A positive match verifies those strings only. It cannot certify the meaning of a formula or diagram.

The [hosted readback](hosted-readback.json) compares accepted sources with their inputs. For each distinct answer, compare `desktop` in the public snapshot and retrieve images through `problem.source` using the answer ID and original source ID. For an AX-only repeat use the same operation to retrieve the alias. All 48 returned PNGs matched byte for byte. All 62 exposed metadata records matched exactly. Ten repeats that included an image returned the PNG only. Their separate metadata is marked unavailable. A duplicate receipt therefore does not imply a failed upload.

For a separate interpretation check, open [the controls](controls/index.html) with the same window size and advance once per view. Each pair isolates the corresponding task using original text. Run AX-only with the viewport filter, screenshot and viewport hybrid. In all 24 views the AX strings matched the displayed exercise, including line breaks. Firefox also exposed the title as a heading. The check allows this duplicate. The exercise region in each pair of screenshot and hybrid PNGs matched pixel for pixel. Controls add zero to the count of live sites.

| Matched source | Chrome | Firefox |
| --- | --- | --- |
| Oranges | [Two views](recordings/equal-chrome-oranges.mp4) | [Two views](recordings/equal-firefox-oranges.mp4) |
| Flight | [Two views](recordings/equal-chrome-flight.mp4) | [Two views](recordings/equal-firefox-flight.mp4) |
| Workers | [Two views](recordings/equal-chrome-workers.mp4) | [Two views](recordings/equal-firefox-workers.mp4) |
| Breaker | [Two views](recordings/equal-chrome-breaker.mp4) | [Two views](recordings/equal-firefox-breaker.mp4) |
| Expiry | [Two views](recordings/equal-chrome-expiry.mp4) | [Two views](recordings/equal-firefox-expiry.mp4) |
| Batches | [Two views](recordings/equal-chrome-batches.mp4) | [Two views](recordings/equal-firefox-batches.mp4) |

## Editing and scrolling

Open the batches exercise in a fresh process. In each phase insert three characters in a comment, undo the edit, scroll the editor and return. Confirm the editor pixels change, then return to the original view within cursor tolerance. Record CPU time for the test browser and children divided by elapsed time, where 100% is one core. Keep a window-only 12 fps recording active throughout. The first AX read here means the first CMLA read in that process. Other accessibility clients may already be active.

| Browser | Phase | CPU % | Edit observed ms | Scroll observed ms | AX ready ms |
| --- | --- | ---: | ---: | ---: | ---: |
| [Chrome](recordings/impact-chrome.mp4) | Before | 13.40 | 622 | 588 | — |
| Chrome | First | 22.42 | 642 | 342 | 67.4 |
| Chrome | Next | 9.70 | 610 | 337 | 55.8 |
| Chrome | Next | 10.22 | 629 | 317 | 59.0 |
| Chrome | After | 14.63 | 592 | 369 | — |
| [Firefox](recordings/impact-firefox.mp4) | Before | 11.24 | 559 | 363 | — |
| Firefox | First | 10.52 | 659 | 338 | 57.8 |
| Firefox | Next | 13.40 | 660 | 329 | 58.6 |
| Firefox | Next | 9.66 | 591 | 327 | 54.1 |
| Firefox | After | 11.91 | 602 | 345 | — |

These timings are upper bounds that include the input driver and checking the resulting frame. A single idle observation itself took hundreds of milliseconds. Chrome's baseline needed a second observation. In the [earlier calibration](recordings/impact-chrome-calibration.mp4) the first observation missed the scroll. The revised check waits for pixels to change with a 2.5 s deadline. An initial Firefox key simulation did not demonstrate an edit and was excluded. The verified workload used system text entry and checked both the edit and its removal. No capture prompt or unexpected change of focus appeared during the measured workload. A Chrome restore dialog and a Firefox translation prompt interrupted setup and were dismissed before measurement. This small sample does not establish a persistent performance change.

Run `node --test docs/plans/rca-reader/captures/comparison/acquisition.test.mts` to check the published inputs and observations. The [CMLA instructions](../../../../../clis/cmla/README.md) include the development flags and native behavior tests.
