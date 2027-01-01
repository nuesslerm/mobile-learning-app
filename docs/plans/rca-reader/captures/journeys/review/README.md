# Landscape Reader visual review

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
