# Landscape Reader visual review

[Hosted Flight Discount comparison and source cards](release.md)

December 31 · GPT-6 vision · original approach · headless web, iPhone 14 Pro landscape, 852 × 393 points at 3×. The full frames include the Dynamic Island, home indicator and harness tap markers. Each clip starts 3.2 seconds into the recording, after test pairing. The UI reads the original saved RCA response and preserves its status. These checks cover how stored answers display. They do not measure fresh inference or simulator behavior.

The reviewer looked at the first explanation, tapped the equation, checked that Done returned to the original view, then opened History and selected the original solution again. The learner is new to programming and has at most first-year university math.

| Recording and harness ID | What a beginner can see | Judgment |
| --- | --- | --- |
| Rotting Oranges · `run-443c52c617964a46` | On the first screen, start at 0, skip the blank cells and follow the increasing numbers. One step costs a minute. Two steps reach the upper right. The lower right is last at minute 4. In detail the equation and all six definitions fit together. | The worked example reads correctly. The overview could state which neighbors change and why an isolated orange gives −1. The source run hit its deadline, so Retry is accurate. |
| Earlier three-case formula · `run-1fe3dc9473618640` | All three rows are visible. The saved answer says BFS and FIFO without introducing them. Its supplied numeric grid assigns minute 1 to the upper-right cell, two steps from the start. | Fails comprehension and example accuracy. This motivated sending initial cells and calculating arrival times from them. Keep the original result visible as a regression case. |
| Flight Discount · `run-ef211fb7be436d19` | The arrow from 1 to 2 shows the fare falling from 3 to 1. The next leg costs 1. The displayed total is 2. The expanded explanation gives a reason to compare flights and keeps both arrows and the total. | The arithmetic is readable. The stored key still uses v where the formula uses a and b, and leaves the set of flights implicit. The source run also timed out. |
| Word Break · `run-851b5db959c51fff` | History preserves every term in the original and alternative formulas, including OR, AND, membership and ranges. Opening the selected row works. | The lettering is legible. The saved original recurrence tests a one-character slice and cannot explain all word lengths. The alternative expresses the general rule, but a novice still needs an example of a split and the meaning of DP. |

The old answers remain failures for instructional quality. Recheck new responses after prompt and deadline work. Include disconnected cells, the no-fresh case, follow-up math, and the same four views on the simulator. The original follow-up question and the assistant’s equation are different fields. A separate unit test exercises that distinction.

Local review recordings were retired on December 31 at the owner’s request. The observations and run IDs remain for comparison.

## Full-screen explanation

### Flight Discount · December 31

GPT-6 vision reviewed the first Chrome hybrid answer on the iPhone 14 Pro landscape web profile. In `run-7c080f66fb167163` the route and total were legible but the formula guide had no definitions. The model enclosed both keys in inline LaTeX parentheses. The parser recognized only dollar signs. That run also failed at the transition to chat because the fresh web profile lacked desktop pairing.

After pairing, `run-7402e10436cd85c6` reopened the same saved answer. Both keys fit beside the diagram and below the equation. The price 3 becomes 1 after the discount and rounding, and the next flight costs 1. The total 2 is correct. The phrase “relaxing flights” still assumes graph terminology. A beginner also needs to know why keeping separate prices before and after coupon use lets us compare all discount choices. The display fix passed. Instructional quality remains open.

### Rotting Oranges

GPT-6 vision reviewed the saved Oranges answer in the web harness on an iPhone 14 Pro landscape profile. The first layout left space below the diagram and pushed the steps below the symbol key. Run `run-8dbb2e04e9a89c16` put the steps under the diagram. In `review-answer-fullscreen.png`, the numbered cells, four-minute result, explanation, formula and four symbol definitions are visible together. The final row is close to the lower edge. The recording scrolls the complete body and returns to the original answer. The diagram makes the answer traceable, but “breadth-first” and “enqueue” still assume prior knowledge. This saved answer does not pass beginner review.

### Flight Discount · January 1

GPT-6 vision reviewed the full landscape frames against a beginner reading the first example. The Chrome hybrid answer in the iPhone 14 Pro web profile (`run-3568fd2f86433bb3`, after and notation, then `run-87acee87e21f19a4`, symbols 1 and full 2) has a readable equation and an illustrated route. Opening the key now explains ∈ even when the response left it out. The explanation of min could suggest comparing individual prices. The comparison must be between complete trips. Show the original fare of 3 becoming 1 and the other leg costing 1.

On the iPhone 17 simulator, `run-095fe6ab3475ebc7` captured a blank right column at full-screen entry. The video at 105 seconds has the equation and rows. The previous visibility check returned before the native equation had a measured height, so the script could also skip scrolling. On the saved Firefox AX answer from `run-d1bffe4808aee690`, `run-52cfd494f28e0d10` now shows the equation on both opening frames. The full-screen and formula views each have two subsequent scroll frames ending with the explanation of ∈ above Done. The controls clear the text. The guide still uses “prefix” and “suffix” where “trip to this flight” and “trip after it” would be clearer. The total still uses Python floor division. Partial pass for readability.

### January 1 · A saved wave and four missing symbol definitions

GPT-6 vision compared the same Firefox Oranges base answer from iPhone 17 run `run-d4346b6d0aefbfcd` with web `run-e4ef9d08d11d6273` (iPhone 14 Pro profile) and simulator `run-fe7b8e79cbe76e77`. No new generation. The original put a literal grid in the example and lost the four code-quoted formula keys. The first web navigation assumed the history item was collapsed. The first tap had already resumed it, so the review now checks whether History is still open before a second tap.

In the split frame the starting orange is at minute zero, blank cells block movement and a chain of four adjacent cells reaches minute four. The colors and numbers follow the example. In the expanded frame the worked grid sits beside the formula. The scroll exposes the last key and cost. The formula detail shows all five rows including the generated maximum operator and Done at the bottom right. The operator means the last cell sets the finish time. A beginner can trace the example. “Breadth-first layers” and “four-direction layer” are unnecessary jargon. A later unsuccessful revision on the simulator leaves a Retry indicator over code in split view. This is a rendering check of the saved answer only.

### January 1 · Numeric starting grid

GPT-6 vision reviewed the full landscape frames from the original approach in Firefox AX Oranges. Web `run-666076a0f084054f` showed slash-separated rows in the example, even though its program passed 5/5 twice. A reader had to infer which two cells were blocked and count the steps. The saved source included a legend and the exact matrix. Use that evidence before treating the numbers as cell types. Leave ambiguous values, unrelated inputs and source text alone.

Web `run-97fffbaaf67a5ae5` reopened that exact answer in History using the 14 Pro profile. In `split.png` the starting cell, the two gaps and minutes 1 to 4 are visible without scrolling. The image and controls clear the island. `review-wave-fullscreen.png` pairs those same cells with the answer, why the last arrival matters and what the symbols mean. The time and space cost explains m and n. The bottom-right button is reachable. The narrow, two-space Python pane wraps the longest comment. The numbered tap and arrow markers in the recording come from the harness. A fresh export needed pairing on the new origin before History was available.

The iPhone 17 replay `run-4aa6dd93c0c63f9b` also reopened the same hosted answer. GPT-6 vision reviewed `split.png`, `review-wave-fullscreen.png` and `review-wave-closed.png`. On the first screen a beginner can see where the spread starts, trace the minute labels around the gaps and see why the last arrival is 4. The expanded screen shows the entire example, the explanation, the key to the maximum and the cost without scrolling. Closing the formula restores the grid and code position. The example covers reachable cells. The −1 case appears in a bullet, without its own diagram. The recording and bundle are available locally. The separate iOS metrics submission was rejected.

The first regression reproduced the missing diagram. The corrected Reader passed 64 domain tests, 9 UI flows and TypeScript checks. The web and simulator checks above reused the existing response without another inference request.

### One flight, one discount

Hosted Firefox screenshot run `run-b2939c3e7880b7d7` gave a correct program, but the first explanation used seven lines of input and output with escaped dollar signs for a single flight. Web replay `run-24e949e22d928401` used the same 3,307 characters locally on the landscape iPhone 14 Pro profile. No new model call contributed to this rendering check.

GPT-6 vision reviewed the split and expanded screens. The arrow shows the cities and the change from 5 to 2. “Half of 5 rounds down to 2” explains why the traveler pays 2. Both the rule and result fit before scrolling. The split view needs scrolling for the remaining steps. The saved source and response stay intact. The diagram requires the stated discount rule, direction, price, calculation and output to agree. The regression failed before the change. All 65 domain tests, 9 UI flows and TypeScript checks passed after it.

## Workers on both Readers

[Capture and receipt IDs, hashes, device, timing, checkout and checks](worker-journeys.json) · [Retained inputs](../../comparison/acquisition.json)

Each journey sends the recorded call and the following declaration through the debug CMLA sender to a private hosted RCA. Chrome supplies AX and the image together. Firefox supplies an image. The Reader runs locally. Every submission used a fresh ID. Both pairs on the landscape iPhone 17 finished before the corresponding web pass on cbec8302a. The later 20403406a experiment used web first. The web profile is a landscape iPhone 14 Pro. The report records the checkout at run time, which can move while a prepared web export remains unchanged.

The Reader displayed both revisions in all eight journeys. The second receipt points to the first, the chat contains one revised answer, and that text matched the stored revision byte for byte. The original Chrome AX and PNG and Firefox PNG hashes matched on both clients. Independent constructor checks caught a defect even though the journey completed. The newer Firefox web answer left out the name field, losing the empty default and the ability to construct the first example. The other seven passed all nine checks. The separate iOS metrics request failed. The private dashboard still serves the harness reports, videos and timelines on this Mac.

| Hosted RCA | Reader | Input | Checks | Recording and report |
| --- | --- | --- | ---: | --- |
| cbec8302a | ios | chrome | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-d8e5fe62e6d3b393) · [Video](http://127.0.0.1:8894/run-d8e5fe62e6d3b393/run.mp4) · [Report](http://127.0.0.1:8894/run-d8e5fe62e6d3b393/report.html) |
| cbec8302a | ios | firefox | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-c8bda110baeca6be) · [Video](http://127.0.0.1:8894/run-c8bda110baeca6be/run.mp4) · [Report](http://127.0.0.1:8894/run-c8bda110baeca6be/report.html) |
| cbec8302a | web | chrome | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-57b070293b8d6a13) · [Video](http://127.0.0.1:8894/run-57b070293b8d6a13/run.mp4) · [Report](http://127.0.0.1:8894/run-57b070293b8d6a13/report.html) |
| cbec8302a | web | firefox | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-840d77ce9338e8db) · [Video](http://127.0.0.1:8894/run-840d77ce9338e8db/run.mp4) · [Report](http://127.0.0.1:8894/run-840d77ce9338e8db/report.html) |
| 20403406a | ios | chrome | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-1f49b3a0bc6375ea) · [Video](http://127.0.0.1:8894/run-1f49b3a0bc6375ea/run.mp4) · [Report](http://127.0.0.1:8894/run-1f49b3a0bc6375ea/report.html) |
| 20403406a | ios | firefox | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-5a8db90d356de494) · [Video](http://127.0.0.1:8894/run-5a8db90d356de494/run.mp4) · [Report](http://127.0.0.1:8894/run-5a8db90d356de494/report.html) |
| 20403406a | web | chrome | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-d868dfd32f7cea1c) · [Video](http://127.0.0.1:8894/run-d868dfd32f7cea1c/run.mp4) · [Report](http://127.0.0.1:8894/run-d868dfd32f7cea1c/report.html) |
| 20403406a | web | firefox | 7/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-39e5e30c3f0fe805) · [Video](http://127.0.0.1:8894/run-39e5e30c3f0fe805/run.mp4) · [Report](http://127.0.0.1:8894/run-39e5e30c3f0fe805/report.html) |

### Input comparison in the dashboard

The [aggregate view](http://127.0.0.1:8894/trends.html#sequences) defaults to B4 Python and the Python verification experiment. Using the dashboard's distribution functions on the January 1 measurements, 12/20 candidate groups on fe6249650 had all six scored presses on the same task, target, Reader and source browser. Unmatched groups remain in the full results. Notes and controls have their own experiments.

| Input | First | Latest | Needed press two | Lost the answer | Neither | Model calls |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| AX | 10/12 | 11/12 | 1 | 0 | 1 | 32 |
| Screenshot | 10/12 | 12/12 | 2 | 0 | 0 | 88 |
| Hybrid | 10/12 | 10/12 | 0 | 0 | 2 | 76 |

These figures apply to the matched subset only. They are separate from the later design work. The sample does not establish one best input. The owner selected hybrid as the default. Keep the two single-input actions available.

### Word Break follow-up

A local RCA follow-up asked why a valid prefix and a dictionary word are both required. In chat the question and its display equation share one line. The first attempt waited for a changed selection after reconnecting, but the Reader had correctly kept the last local choice. Opening the existing discussion in History reproduced the actual problem in `run-ee819bbcf1a45eb3`. The follow-up showed a flattened subscript.

Parsing the expression independently restored the notation. In `run-815eb667b9dbefe6` and `run-7e58544205eae1ce`, the last line still sat below the list boundary. The list now measures the row relative to the content and uses the available height above the controls. It stops repositioning after the reader begins dragging.

GPT-6 vision reviewed the full landscape frames from the 14 Pro browser device in `run-abf9eef572aaffc8`. In position.png the original, alternative and selected follow-up are visible together. The final row displays the range under the OR sign, the AND sign between the two conditions, membership and both indices. The check mark and closing control remain separate. The previously saved original example still only checks a one-character slice. This is a rendering check. The test did not regenerate that explanation.

The single-line regression failed before the change. All 67 domain tests, 9 UI flows and TypeScript checks passed after it. Inputs with two prices, an incomplete equation or two separate expressions stay in text.

On the hosted iPhone 17, an old simulator bundle in `run-17785d0ff7c193a1` still flattened the follow-up. A fresh export in `run-a8f3fdcfd358acd1` showed the selected formula but broke the **original** display above it. In word-history.png it read only `dp[0] = dp[i] =`. The native renderer moved each term out of a live DOM collection as it traversed that collection. This skipped every other term. The native regression reproduced that exact result before the change.

Taking a snapshot before moving terms kept both right-hand sides. GPT-6 vision reviewed the saved conversation in iPhone run `run-17e41ad07ea7e776`. In word-history.png the original starts with a true empty prefix and shows the OR range, earlier prefix, AND and dictionary test. The complete selected question and equation fit above the bottom-right close button. Tapping the selection returned to the same revision in word-reading.png. A beginner still needs the explanation to understand *why* both tests matter. This verifies legibility in History, not the educational quality of the original answer.

All three formula tests passed along with 67 domain tests, 9 UI flows (`flow-8a583d53b4acc00b`) and TypeScript. The iPhone recording and report were published to the local bundle. The separate test-metrics endpoint refused the iOS row with HTTP 400.

### Five symbols on one line

GPT-6 vision reviewed the original Firefox screenshot answer in iPhone run `run-31f1544408adcd82` (review-1-fullscreen.png). The model supplied five definitions on one line. The key attached all of them to the first symbol, then defined max twice. The steps counted two starting oranges while the diagram had one.

The local iPhone 14 Pro browser replay used the 2,891-character saved answer without generating again. The first replay (`run-d53c2fb42af159af`) lacked the separate source image. Restoring the original PNG (SHA-256 prefix `87adee6ecdaff3`) removed the warning in `run-d248efed0a651c84`. The Reader splits only at a new symbol definition. For a wave with minutes and bullet steps, the same computed grid now supplies the steps and result. The stored answer stays intact.

* **split.png** shows both branches of the equation, the question in two lines, the start at zero and the four-minute answer to the left of the island. From the upper left, two moves to the right reach a dead end. Going down, right, down and right reaches the last orange. The two blank squares cannot carry the spread. An isolated fresh square would give −1.
* **review-wave-explanation-1.png** reaches the remaining steps and cost. **review-wave-fullscreen.png** and **review-wave-formula.png** show five separate keys for the result, each arrival time, the index, maximum and unreachable result. The diagram and final key fit. The harness swipe trail crosses the equation on playback. Done remains at bottom right. The original response still uses “queue” without defining it.
* **Code.** In `run-2fd9283a73b6f7dd` the loop appears after the initialization. The first draft explains why all sources start at zero, how each neighbor gains one minute and why unreachable cells make completion impossible. The [video times](../../quality/streams.md#first-lines-in-an-actual-reader) separate the first line from complete code. The reopened Oranges program in split.png shows the two-space steps into the class, method, nested loops and conditional. A separate regression exercises tabs and four spaces during streaming and reopening and checks the original program.

All three new regressions first failed on the saved input or its variations. The Reader passed 70 domain tests, 9 UI flows (`flow-75d042fabe4d5555`) and TypeScript. The browser replay exercises presentation only.

### The three late answers

GPT-6 vision reviewed the saved base programs from the [automatic recovery trial](../../quality/reliability.md#january-1--what-does-another-15-seconds-buy) on a fresh headless iPhone 14 Pro browser device. These are visual replays, separate from the timing study. No new generation. The original, revised and hybrid programs each passed all four execution checks.

| Input | Before | After | First screen and inspection |
| --- | --- | --- | --- |
| Chrome hybrid | run-a43fa9a2744448ef | run-9dc910bdbe08d4eb | split.png shows the full minimum, two labelled flights and rounded total of 2. Formula detail scrolls through every symbol, including the normal prices before and after the flight. |
| Firefox screenshot | run-979d9b9f02177a8b | run-d594f93273b192c5 | split.png used to repeat the complete input above the route. Now Illustration introduces the three paid prices and a single total. Rounding 7 down to 3 saves 4. Discounting 5 saves 3 and discounting 3 saves 2. The chosen discount gives 3 + 5 + 3 = 11. |
| Firefox second view | run-690c78db9429f64e | run-4bc26a6dfe4c0bc9 | split.png replaces repeated price prose with one equation. The first flight drops from 3 to 1. The next costs 1. Choosing the other discount would cost 3. A direct flight at 7 would also cost 3. The displayed total of 2 wins. |

In the last replay, review-fare-fullscreen.png explains why each possible discounted flight needs a cheapest way in and out. The key maps the two sums to the starting and destination cities. review-fare-symbols-1.png shows rounding and the minimum over complete candidate totals. The words “adjacency” and “edge” are still less clear than the expanded explanation. The harness trail overlays parts of the equation while scrolling. The equation, cost and last key are reachable above Done. Closing restores the original split view.

The Reader retains the stored example. It only folds a numeric list when the labelled route accounts for every listed edge, one halved price rounds correctly and the paid amounts add to the stated total. The two new tests failed before this change. Incorrect totals, unrelated prose, changed input edges and conflicting prices keep their original text. All three recorded flows passed, along with 72 domain tests, nine UI flows (flow-a1e83e37fab4e896) and TypeScript.

## First example and declared options

[Service 43016214c](https://github.com/nuesslerm/mobile-learning-app/commit/43016214c) ran on the private Mac. The two local pairs had kept both fields open on the first attempt. Only one hosted first answer did so. The first page shows a constructor call. Guessing values that happen to match a later declaration still fails the evidence check.

The [journey records](worker-journeys.json) include field annotations from the first saved Python syntax tree and nine constructor checks against the second page. Times run from submission through the observer seeing settlement. All four revisions corrected or preserved the defaults and argument forms. Eight new identities, both ordered capture hashes per pair, four matching chat histories and all recordings were verified.

| Reader and source | First model of type | First / second (s) | Revision | Private replay |
| --- | --- | ---: | ---: | --- |
| ios · chrome hybrid | `str` | 11.17 / 13.16 | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-22f290476f61219f) · [Video](http://127.0.0.1:8894/run-22f290476f61219f/report.html) |
| ios · firefox screenshot | `str = 'module'` | 15.42 / 12.08 | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-1d5553d1a4cd8046) · [Video](http://127.0.0.1:8894/run-1d5553d1a4cd8046/report.html) |
| web · chrome hybrid | `Literal['module']` | 12.71 / 16.62 | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-ab1ff55e4e5200fd) · [Video](http://127.0.0.1:8894/run-ab1ff55e4e5200fd/report.html) |
| web · firefox screenshot | `Literal['classic', 'module']` | 11.69 / 13.36 | 9/9 | [Timeline](http://127.0.0.1:8894/rca.html#run-c3dec2fc01f445e8) · [Video](http://127.0.0.1:8894/run-c3dec2fc01f445e8/report.html) |

GPT-6 vision reviewed the first views. The relationship arrows connect named records and the short bullets describe module loading. On the iPhone screenshot case, the code still assigned module as the default despite the model describing that default as unspecified in Sources. On web the Chrome model restricted type to one literal and the Firefox model anticipated two. All three are model errors before rendering. Keep the final 36/36 separate from the first 1/4. The iOS metrics endpoint rejected both rows with HTTP 400. The individual reports and videos are present.
