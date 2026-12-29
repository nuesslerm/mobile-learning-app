# Landscape code reader

Open the [reader prototype](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=404-24950&starting-point-node-id=404%3A24950&scaling=scale-down&hide-ui=1) on an empty editor. Tap **+** to start the prepared Word Ladder II example. The [storyboard](https://www.figma.com/design/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?node-id=404-24945) shows the arrival sequence. The examples simulate processing. This plan specifies the intended product.

## Problem statement

A learner props an iPhone 13 Pro sideways and reaches up from the bottom corners with both index fingers. They often look elsewhere between glances. When they look back, they need to recognize the question, see the answer and connect it to the relevant lines without hunting for their place. They want to see as much code as possible, navigate without losing their place and get another presentation or explanation without leaving the code.

## Solution

Use the full 844 × 390 pt landscape viewport, respecting the notch and corners. Code and Explanation extend under the floating controls to the right and bottom edges. Keep the compact action rail at the right edge and the minimap on by default.

Open Explanation to compare solutions and revisit follow-ups alongside their code. The naive entry establishes the problem. Later entries lead with the optimization question or the full follow-up. Previous and Next move through entries. History switches problems and paths. New results leave the current selection and layout alone.

## User stories

1. As a learner, I want new solutions to open in plain Python 3 so I can read without annotation overhead.
2. As a learner, I want Python 3 and structured pseudocode at the same algorithm step so I can compare representations.
3. As a learner, I want the problem statement alongside each approach so I can compare the approaches and their costs.
4. As a reader, I want automatic columns and manual overrides so long expressions remain legible.
5. As a reader, I want to choose the best column count automatically while keeping my reading settings.
6. As a reader, I want a continuous single column so the next function fills available vertical space.
7. As a reader, I want each adjustment to take effect immediately so I can try several settings without confirming each choice.
8. As a reader, I want to move or hide the minimap and reveal the last line underneath any floating controls.
9. As a reader using either index finger, I want every routine action available through buttons in three presses or fewer.
10. As a returning learner, I want independent state for each implementation and personal defaults for unseen solutions.
11. As a learner, I want AI to interpret a screenshot of a problem and any visible code so I can study the task and compare solutions.
12. As a learner, I want to ask a follow-up through a change in a subsequent screenshot, audio or RCA chat and read the answer alongside the relevant code.
13. As a learner, I want the same generated material available as context in regular RCA chat so I can continue the discussion there.
14. As a learner, I want to see exactly which question an explanation answers, identify the relevant code at a glance and move between versions without opening a menu.
15. As a learner, I want to put the explanation away and still see the lines that answer my question.
16. As a reader, I want to scroll the code and use a dimmed control on the first press without having to bring the controls back.

## Implementation decisions

### Analysis and follow-ups

- Start with an empty code pane and one instruction pointing to **+**. With no problem, **+** starts a new problem. With an active problem, the glass menu replaces **+** in place. **New problem** starts a fresh capture context. **New question** takes the selected entry as the branch point, even when it is the last entry.
- Process each incoming screenshot immediately in its assigned context. There is no Analyze button, batching pause or separate processing screen. Show the tentative problem as soon as it can be inferred. Render code or explanation as soon as either is ready, then fill in the other pane. Keep Explanation open until the learner minimizes it.
- Process later screenshots in parallel. Compare the title, signature, overlapping text, examples and code in capture order. Use time as supporting evidence. Prefer newer evidence when edits conflict. Ignore duplicates, stitch overlapping sections once, preserve indentation and let constraints enrich the problem without inventing a question. A late result stays with its original path.
- Preserve a visible implementation as a captured solution and assess it separately. When evidence supports distinct plausible questions, keep alternative answers on forks from the same context. Avoid clarification prompts. Keep the last usable answer visible on failure and let the learner retry in context.
- Work from the available evidence. State assumptions that affect the answer in the explanation. Leave missing constraints unknown and qualify correctness when the capture is incomplete.
- Keep the original screenshot, detected changes and detailed assumptions in RCA chat. Include any assumption that affects the result directly in the answer.
- Treat questions from screenshots, audio and RCA chat identically. Associate each with the problem, solution version and relevant algorithm steps at the time of asking. Opening an answer restores the context in which the learner asked, even if they have since changed views.
- Generate the content once. The reader and regular RCA chat each present it in their own layout, including the problem, code, complexity analysis, questions, answers, changes and traces.
- Break down the problem statement, including the inputs, expected output and constraints visible in the capture. Offer up to three distinct solutions, from brute force through standard and advanced optimizations where applicable. Explain what each optimization changes and why.
- Provide plain Python 3 and structured pseudocode for each solution. Defer typed Python. Give each solution its own time and space complexity analysis in Big O and explain the contributing operations.

### One numbered sequence

Each path through a problem has its own numbered Explanation. Start with the available generated approaches in increasing order of optimization. Give the naive solution position 1, then include standard and advanced optimizations only where they are distinct. Append one entry per completed follow-up in order. With two approaches the first answer is 3. With three it is 4. A captured attempt stays distinct from the generated approaches.

The position answers “where am I on this path?” A trace can add a position without changing the code. A clarity rewrite creates a revision that preserves behavior. A requested change such as adding a cache can change behavior. Keep the corresponding Python, pseudocode, comment levels and complexity analysis together. Changing the presentation never adds a position. See [ADR 0003](../../adr/0003-number-explanations-within-a-problem.md).

Always display **current / total**, including steps 1 and 2 and the shared prefix. Count only available entries on this path. At 6/6, one completed answer makes the counter 6/7 and enables Next. Reading it moves the selection to 7/7. Rendering another part of an existing answer leaves both numbers unchanged.

### Opening and navigating Explanation

1. In code, tap **?** to open Explanation at the saved entry, or at 1 on a first visit. The initial capture can open it automatically. Minimize replaces **?** in the same slot. Do not duplicate **?** in Explanation.
2. Split the phone into two flush, equal panes. Show one code column on the left and Explanation on the right by default. Allow the preferred side in User Settings. Scroll independently. Keep the enabled minimap over the code. Avoid inner corners, gutters and reserved control bars.
3. Start the naive entry at the condensed problem and each later entry at its question. Use the same [answer structure](#answer-structure) for generated approaches, follow-ups, rewrites and traces.
4. Keep the same right-edge alignment and 44 × 44 pt targets for reading options, History, Focus when available and Minimize. Keep Previous, current / total and Next horizontally beside the bottom of the rail. Disable unavailable directions. Each press advances one entry and starts its explanation at the top. Next at a branch point continues Original.
5. Minimize to restore the reading layout with the selected version, mode, highlighted steps and reading anchor. Keep the highlights visible in Full code as well as Focus, including across column breaks. The same question mark reopens Explanation. Returning to a follow-up rewrite must keep the rewritten code.

### Switching between two columns and Explanation

For the same entry, code view and reading settings, keep the first visible column stationary when Explanation opens on the right. Reuse the column’s text origin, line breaks, line height, guides, shading and highlight bounds. Leave the column break in place. Scroll down for the continuation that was beside it. Preserve this behavior when Auto chooses two columns.

Fade the changing pane and controls in and out. The prototype uses a 180 ms ease-out, including the first dismissal. Keep the phone corners clipped throughout. A stationary line should remain legible through the fade without a second offset copy.

If the learner scrolls only the explanation, minimizing restores the identical spread. If they scroll the code into the continuation, restore the spread containing their new reading anchor. For a different solution, focus, language or layout, follow [ADR 0001](../../adr/0001-preserve-reading-position-across-code-views.md#keep-the-visible-column-still).

### Answer structure

Use the same reading order in either pane position. Give the first glance to the question and answer. Keep them together above the example. Flow the example, takeaway and supporting detail directly after the answer. Size each section to its content so the next paragraph can use any space above the fixed controls. Let longer content scroll naturally.

1. **Question.** Start directly with compact, distinct text in the accent color. For the naive solution, use a condensed problem statement covering the inputs, task, rules and expected output, including any no-result case. For entry 2, label the improvement **Optimized**. Use **Further optimized** for a distinct third approach. Ask what work each saves. For a follow-up, show the complete question, wrapping as needed. Omit the breadcrumb, problem title, version heading and repeated prompt.
2. **Direct answer.** Give the result and the reason in one or two short sentences. Use high contrast and ordinary reading size. State any assumption that changes the result here.
3. **Worked example.** Show the decisive change in the data. Use aligned values for successive events or a branching diagram for alternative paths. Keep labels consistent with the code. Someone glancing back should be able to see what happened without tracing a paragraph.
4. **Takeaway.** Name the operation that explains the result. Use relevant counts for a trace.
5. **Code walkthrough.** Explain the relevant operations in execution order and how each optimization changes them. Keep the original capture in RCA. Omit external problem links and placeholder actions. A future source action would need to open the actual capture.
6. **Time and space.** Finish the walkthrough before analyzing costs. Define the variables, identify the contributing operations and distinguish search, storage and output costs. Avoid duplicating the cost summary above the walkthrough.

| Part | [Friendship](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=145-25727&scaling=scale-down&hide-ui=1), entry 2 after Next | Word Ladder II, entry 4 |
| --- | --- | --- |
| Question | Optimized · Can we avoid relabeling everyone? | Why can’t I remove a word from unused as soon as I find it? If dog already found cog, what would I lose by skipping it when I get to log? |
| Answer | Merge smaller trees into larger ones. At time 9 the last two groups join. | You’d lose the path through log. Keep cog available until the entire round ends. |
| Example | The rows at times 4, 7 and 9 show the group count falling from 3 to 2 to 1. Emphasize the final merge. | Show both routes from `hit` through `hot`, branching to `dot → dog` and `lot → log`, then meeting at `cog`. |
| Takeaway | Attach the smaller tree to the larger one. | Remove the whole level together. Two shortest paths, four moves each. |

### Generating comparable solutions

Preserve names, helper boundaries and ordering for unchanged work across generated approaches. Extract a function when it isolates a meaningful change. In Word Ladder II, the first two approaches use the same `neighbors(word)` scan. The second replaces path copying with parent links and a reconstruction helper. The third changes neighbor discovery to one-letter substitutions and keeps reconstruction intact. Give each example complete runnable Python and corresponding pseudocode.

#### Python dependencies

Prefer explicit operations and built-in data structures so the learner can see how the algorithm works. Use a library helper only if spelling it out would materially lengthen the solution. Restrict imports to modules confirmed as preloaded in the [LeetCode Python 3 environment](https://support.leetcode.com/hc/en-us/articles/360011833974-What-are-the-environments-for-the-programming-languages). Availability for manual import alone is insufficient. Use an explicit alphabet for Word Ladder II. The prepared examples use only collections imports, including `defaultdict` for predecessor sets and `OrderedDict` for the compact LRU example.

**Imports** defaults to **Hidden** in Code options and the Explanation reading menu. Use the same ellipsis as a folded code section for a nonempty import block. **Shown** reveals the exact imports, including valid wrapping in narrow columns. Keep one choice across both menus and apply it immediately. Pseudocode and dependency-free solutions have no import marker. Preserve executable source, code focus, reading anchor and entry number when changing visibility.

Choose the smallest set of operations that explains the entry. Mark decisive lines at the leading edge and give supporting context a lighter background so the reader can distinguish them at a glance. Link the explanation to logical steps in both views before wrapping or splitting code into columns. A text match on a loop or variable name cannot establish relevance.

| Entry | Highlight | Why |
| --- | --- | --- |
| Naive | Initial path, first successful depth and path copy | These show what gets copied and why only shortest paths survive |
| Optimized | Creation of `parents`, recording each predecessor and reading those links during reconstruction | Together they explain how one queued word preserves multiple paths |
| Further optimized | Neighbor generation and the set membership test | This is where the dictionary scan is replaced |
| Follow-up about removal | Level retirement, membership and saved link, with a comment explaining why both parents get a turn | The code answers the question without requiring the pane to stay open |

An explanatory answer can attach comments to those operations without changing the executable solution. Highlight the added comments with the relevant lines. Hidden suppresses comments while preserving code highlights. Recompute the highlighted ranges after reflow, language changes and density changes.

### Focus and Full code

- Focus stays selected until the learner chooses Full code. Previous, Next, a fork, returning from History, incoming answers and minimizing all preserve that choice. Each entry supplies its own relevant operations. The naive baseline shows all steps without a toggle and leaves the preference intact.
- Focus keeps useful context and marks omitted sections with ellipses. Expand or collapse the surrounding code as a unit. Full code shows every operation with the relevant lines still highlighted. Import visibility is independent in both modes.
- When new breaks are needed, reflow at the current font size, line height and visual indentation. Preserve the code view, comment length, guides and scope shading. Opening Explanation, toggling focus and changing entries must not reset preferences or shrink code to fit. Wrap at word or expression boundaries and scroll when needed.
- Restore the corresponding algorithm step when the available width changes. Keep each solution’s anchor separate from the shared choice of mode. See [ADR 0001](../../adr/0001-preserve-reading-position-across-code-views.md).

### Answer arrival and conversation history

- The badge counts distinct follow-up screenshots successfully processed on the active path. Start at zero for a fresh problem or fork. Exclude the initial problem capture, generated approaches, duplicate uploads, failed attempts and audio or chat questions. Hide zero. Keep read status separately. Reading an answer never decrements the capture count.
- Put the badge on **?** in code and on the single History control in Explanation. A completed answer updates the total once without moving the current selection, either scroll position or an open menu. A retry of the same capture cannot add a second answer or badge increment.
- **New question** creates an alternative continuation on success. Preserve the shared prefix through the selected entry and keep later answers on Original accessible. Keep failed, pending and cancelled work out of the numbered sequence. See [ADR 0002](../../adr/0002-linear-reader-history-and-rca-forks.md).

### One reader for every problem

Word Ladder II, LRU Cache, Sudoku Solver and Earliest full connection share the same controls and the same History list. Only the content, available entries, saved reading state and layout choices vary. Even a long Sudoku solution uses the regular Columns menu. A problem never introduces its own toolbar.

History stays in Explanation when changing problems. Start an unseen problem at 1. After expansion, the main problem row resumes Original. Each fork resumes its own saved entry, starting at its first distinct answer on a first visit.

### Choosing a continuation

- The History button shows a clock except at an entry with a direct fork. There, replace the clock with one fork icon in the same slot. Both open History. The fork icon opens it focused on the continuations from this entry, including Original and the selected path. Keep the horizontal arrows free of fork controls.
- History replaces the explanation pane and keeps the code visible. Expand the active problem by default. A first tap on an inactive branched problem previews its paths without selecting one. Unbranched problems open directly. Collapse with the chevron or dismiss to clear the preview.
- Group Original and numbered forks beneath the problem. Wrap each initiating question in full, size rows to the text and mark selection with tint and a check. Make the whole row tappable. Omit revision lists, ranges and redundant labels. Open the selected path at its saved distinct entry or the first distinct answer.
- Let the list scroll behind a floating × in the Minimize slot (44 × 44 pt at x 791, y 324 on the reference phone). Allow the last row to scroll clear. Dismiss without changing entry or moving either pane.

### Word Ladder II prototype

The initial statement asks for all shortest dictionary chains from `hit` to `cog`, changing one letter per move. Return an empty list if no chain exists. With three approaches ready and entry 3 selected, successive screenshot answers change 3/3 to 3/4, 3/5 and 3/6. The badge goes from hidden to 1, 2 and 3.

| Original | What to look for |
| --- | --- |
| 1/6 | Copy complete paths and scan remaining words. |
| 2/6 | Save parent links and reconstruct the paths at the end. |
| 3/6 | Generate one-letter neighbors and check membership. History offers the prepared fork from 3. |
| 4/6 | Removing `cog` when `dog` finds it would discard the route through `log`. |
| 5/6 | A clarity rewrite separates candidate generation from the skip condition. |
| 6/6 | One queued word retains two parents. Show a clock until a fork starts here. |
| 6/7 → 7/7 | A fourth screenshot answer counts paths. The trace stays selected until Next. |

Fork 1 shares entries 1–3. Its 4/5 counts the two routes without constructing them. Its 5/5 also returns one example. Separately, choose **New question** at 6/6 to keep a count and one example on a fork from 6. Previous from that answer returns to 6 with the fork icon. Entry 5 still shows a clock.

The Figma walkthrough uses fixed questions, timed arrivals and prepared branches. Live analysis, audio, inference, delivery, arbitrary forks and RCA synchronization remain implementation work.

The Word Ladder II prototype supports four tap destinations on its horizontal minimap. In the Figma player, selecting the last section in a single column brought `return build(end)` into view. Selecting the first returned to the start. Changing the font size updated the code while the menu stayed open. Continuous minimap scrubbing remains planned. The four sections describe this example only.

### Reading and navigation

- Keep User Settings, Code options and Columns together on the right. Place **+** above **?** in a second compact group. The menu takes over its trigger area and overlays the minimap. Keep the rail mounted beneath it, including during dismissal and version changes. Code options groups language, font size, indentation, comment density, comment length and imports. Explanation also offers both comment settings and imports. Use nested glass pickers for values. Apply changes immediately without Done.
- On opening Explanation or touching controls, show the controls and enabled minimap at full opacity. After about two seconds of inactivity fade both to about 10% opacity. Code interactions may dim them. A dimmed button acts on the first press. Menu taps never pass through to the code. Use touch behavior throughout, without hover or a general hide gesture.
- User Settings opens as a sheet on the right half. Use five variable-width tabs for code, layout, two groups of reading aids and toolbar customization. Scroll the tab strip horizontally by touch or side arrows and scroll overflowing options vertically. Allow toolbar reordering. Each tab has a compact Reset at the top with confirmation scoped to that tab. Keep settings changes separate from adjustments to the current solution.

| Action | What changes | What stays the same |
| --- | --- | --- |
| Adjust language, font, indentation, comment density, comment length, imports or columns | Reflow the code and update the minimap | The anchored step, selected answer and personal defaults |
| Jump with the minimap | Locate the target in the current code | The solution version, answer, mode, highlights and capture count |
| Choose Previous or Next in Explanation | Select the adjacent entry and its code focus | The current problem and chosen reading mode |
| Choose a problem in History | Resume Original or the chosen fork at its saved entry and scroll positions | The state of the path just left |

### Minimap navigation
- A single column scrolls vertically. Multiple columns advance one column at a time, retaining overlap. Horizontal swipes over code and vertical swipes on the rail are shortcuts. Leave extra travel at the end so text clears the overlays.
- Float the translucent minimap in the lower right without reserving space in the code layout. Bottom shows miniature columns of upright code in reading order. Left and Right use vertical maps. Off leaves direct scrolling and swiping available. Omit paging arrows and a separate progress indicator in every placement.
- A tap locates a region in the selected code. Scroll to it in a single column or bring the corresponding column into view in a multi-column layout. If the region is already visible, indicate it in place. Keep the destination cue distinct from the explanation’s highlights. Map interaction restarts the same visibility timer as the rail.
- For continuous scrubbing, enlarge the map slightly during contact and track the destination as the finger moves. Verify this on a device separately from the prototype’s tap destinations.
- Restore the first fully visible line through the corresponding step and briefly indicate the relocated block. When that cue fades, retain the selected entry’s highlights. See the [reading-state decision](../../adr/0001-preserve-reading-position-across-code-views.md).

### Typography and layout

- Start at 11 pt with 1.2× line height and two spaces of visual indentation. Code options changes font size and indentation, including four spaces. Copying preserves the underlying source. Temporary magnification must preserve layout and position.
- Offer Auto and one, two or three columns. Auto favors a complete solution with the fewest wraps. Otherwise maximize visible source lines while penalizing wrapping. Prefer two columns when comparable. Auto chooses an existing column count. Use exactly the manual layout for that count, including margins, toolbar clearance, line height, font size, indentation, comments and reading anchor.
- Break at arguments, operators and collection boundaries. Keep short functions together, avoid stranded declarations and label continued scopes. Widths may vary roughly 20% if that materially reduces wrapping. Hold widths stable during navigation. In Columns, group the count, minimap visibility and break preference. Support continuous flow, function boundaries and loop boundaries. Offer three columns only when enough content fits at the current settings. The map tracks the actual scrollable region, including the final viewport.
- Set comment density to Hidden, Sparse, Medium or Dense. Default to Medium so each major operation explains its purpose. Independently choose Brief or Full for comment length. Hidden removes comments entirely. Full adds rationale and edge cases to the same annotated steps.

### Content and preferences

- Structure pseudocode around ALGORITHM or DATA STRUCTURE, named functions, uppercase control flow, explicit END markers, `<-` assignment and `//` comments. Preserve operations and edge cases. Give closing keywords lower emphasis.
- User Settings holds personal defaults, themes (Dark, OLED, Light), placement and reading aids. Enable indentation guides, subtle scope shading, paired bracket colors, semantic colors, sticky scope labels, smart breaks and compact blank lines by default. Line numbers start off. Reclaim their gutter and recompute Auto when disabled.
- Use neutral adaptive glass. The menu takes over the trigger area and collapses back on dismissal. Evaluate native Expo UI menus on iOS 26 against the [Apple toolbar demonstration](https://developer.apple.com/videos/play/wwdc2025/323/?time=447). An exact transition from a custom vertical rail still needs device verification.

## Testing decisions

Test the visible reader and its saved state. Use the existing editor preference and native header flows as precedents. Keep EarliestFullConnection and MaxElementUnionFind. Use Word Ladder II and LRU Cache for longer examples.

| Given | When | Then |
| --- | --- | --- |
| A reader at path halving in Find | Switch to pseudocode and change indentation | The same step remains visible and the source is unchanged |
| A saved solution and an unseen implementation of the same problem | Open the alternative, then return | The alternative starts at personal defaults while Explanation stays open. The original restores its own state |
| A short function followed by another | Select one column | The next function follows immediately and vertical scrolling reaches the end |
| A minimized full follow-up | Switch through one, two, three columns and Auto | The same answer visibly reflows at each width with no fixed overlay obscuring it. Its comments, selected language and code focus remain associated with the same steps |
| Medium density and Brief comments | Change length to Full, then switch density to Hidden | The same operations receive longer comments before all comments disappear. Highlights stay anchored |
| A generated Python solution | Inspect the source with imports shown | Each dependency is confirmed preloaded and justified by the code it saves. For Word Ladder II, the alphabet is explicit |
| Focused entry 5 with imports folded | Show imports, change versions, then hide them from Explanation | The marker and imports replace each other. Focus, highlights and source survive. Both menus agree |
| Pseudocode or Python without imports | Toggle import visibility | No placeholder, blank row or Python import appears |
| A generated approach | Scroll through its explanation | The code walkthrough precedes the time and space analysis. No external problem link appears |
| A short solution and a long Sudoku solution | Inspect Columns at the same font size | Offer three columns only when all three can carry meaningful content |
| Word Ladder II entry 2 | Switch from two columns to Auto | The same lines occupy the same positions and the same text stays reachable under the toolbar |
| A minimized follow-up | Tap the final section of the bottom map | The reader locates the last part of the selected code without changing versions. No paging arrows appear |
| The current solution at 11 pt | Select 12 pt and Dense, tap outside, then reopen Code options | Both changes appear immediately and remain selected. Dismissal leaves the toolbar opaque and personal defaults unchanged |
| A minimap jump followed by a change of language and column count | Locate the same algorithm step | The map matches the reflowed code and the answer number and capture count are unchanged |
| All code already visible | Tap a map section | A destination cue appears without pushing other lines off screen or clearing the code focus |
| Minimap set to Off | Scroll or swipe, then open Explanation | Direct navigation still works. Only Explanation has Previous and Next arrows |
| A visible right-hand minimap | Select Bottom, then tap code twice | The horizontal map stays visible and the map dims with the rail |
| A dimmed minimap | Scrub to the end and release | Both controls brighten for about two seconds, then fade together. The viewport ends at the edge of the map |
| The last code block | Advance to the end | No text is trapped behind the controls |
| An empty reader | Start a problem and deliver the explanation first, then repeat with code first | Each part appears as ready. Neither order closes Explanation or requires Analyze |
| Two captures being processed | Switch contexts before the older one returns | The old result stays with its original path and cannot displace newer evidence |
| A dimmed rail with badge 3 | Press **?** once | Explanation opens with bright controls. Only History carries the badge there |
| Friendship entry 2 and Word Ladder entry 4 | Inspect each at 844 × 390 pt | Both start with the question, answer, example and takeaway in that order. No heading precedes the question. The decisive merge or both paths are visible above the controls |
| Two generated approaches | Receive the first follow-up | It becomes entry 3 and the current position stays unchanged |
| The naive entry | Open Explanation | The problem, rules and expected output precede the approach. Full code is visible and there is no Focus button |
| Entry 2 in Focus | Go back to 1, then forward to 2 | Entry 1 shows all code. Entry 2 resumes Focus |
| An optimized entry | Open Code options, switch to pseudocode and tap outside | The picker returns to Code options. Only the language changes. The toolbar returns opaque and the entry stays selected |
| Five settings tabs with short and long labels | Scroll the tabs by touch and arrow, then scroll overflowing options | Both ends remain reachable. A confirmed Reset affects only the selected tab |
| A customized rail | Reset order | One Code options control returns. **+** sits above **?** |
| Focused step 5 | Open the comment menu, change a value, dismiss and change versions | The menu replaces the trigger and covers the map. The rail remains available on dismissal, including after fading |
| A short answer | Inspect the area above navigation | Supporting detail follows the example without a fixed-height blank spacer |
| Word Ladder entry 2 through 6 | Toggle the mode twice | The same version and question remain selected. Only surrounding code changes |
| Focus on step 4 | Go back through 3 to 2, expand, then advance to 3 | Each answer initially focuses its own steps. Entry 3 returns in Full code with its highlights |
| 12 pt, four spaces, pseudocode and hidden comments | Open Explanation and switch versions | Both modes preserve those settings and keep the last line reachable |
| Word Ladder II entry 3, Full code, two columns, Python 3, 12 pt, four spaces, Medium comments | Minimize and reopen twice from the same spot | The comment wraps before “advancing.” in both views. The first column ends at `return next_level`. Neither the text nor its highlights move. There is no dark strip between panes |
| The same entry with Explanation open | Scroll the code past `return next_level` | `def build` follows in reading order. Scrolling reaches the final return while the answer stays put |
| A shared entry with a fork | Inspect the controls and choose Next | History alone shows the fork icon. The horizontal Next chevron continues Original |
| A question spanning several lines | Scroll the answer, then the code | Neither pane moves the other. The controls stay reachable and the whole question is readable |
| Entry 4 scrolled to its end | Advance to 5 | The next explanation starts at the first line of the new question |
| Entry 4 in Full code | Minimize, change columns and wait for the anchor cue to fade | The removal and parent-recording lines remain highlighted in the full implementation. Reopening restores entry 4 and its mode |
| Two entries that use identical code but address different steps | Change entries and minimize | The visible highlights belong to the selected answer even though the solution version is unchanged |
| A rewrite selected on entry 5 | Minimize and reopen | The reader retains the rewrite. Explanation returns to entry 5 |
| Three processed follow-up screenshots | Revisit entries and receive an audio answer | Badge stays at 3. Only the new answer increases the entry total |
| Both panes scrolled at 6/6 | Another screenshot answer arrives | The counter becomes 6/7 without moving either pane. Next opens 7/7 |
| Two long questions that differ only at the end | Open History at the branch point | Both questions wrap fully. Only the selected row has a check |
| Entry 3 with two continuations | Choose Fork 1 in History, then Previous, then Next | Go from 4/5 to shared 3 and then Original 4/6. Every step has a total |
| Counting fork at 5 | Minimize and reopen Explanation | The code still returns a count and one sample path. The original remains available at 3 |
| Original 5 / 6, fork unseen | Tap the question text in Fork 1 in History, advance to 5, then tap Original in History | Open Fork 1 at 4 / 5 and restore Original at 5 / 6. Selecting Fork 1 again restores 5 / 5 |
| Original 6/6 with no fork here | Minimize, select **+ → New question**, receive the answer and return to 6 | History switches from clock to fork at 6 only. Steps 5 and 7 show clocks unless independently branched |
| Forks at 3 and 6 | Open History at each split | Show the corresponding alternatives and Original. Unrelated continuations stay out of the focused choices |
| A later answer exists | Ask from an earlier turn and cancel | No empty fork appears and the later answer is still reachable |
| Word Ladder at 2, LRU Cache unseen | Choose LRU Cache, advance to 3, expand Word Ladder and tap its title, then reopen LRU Cache | Explanation stays open at 1, 2 and 3 on the respective switches |
| Fork 1 at 5 | Open Sudoku, reopen History and expand Word Ladder II | All five problems fit before expansion. Sudoku stays selected and visible until a path is chosen |
| History scrolled to the bottom | Reach the last row, then tap × | The row scrolls clear of the floating button. Close occupies the exact Minimize position and restores both panes |
| Sudoku active, Word Ladder II expanded | Close and reopen History | Word Ladder II is collapsed. Expand it and choose Fork 1 to resume its saved entry |
| Sudoku at 3 | Minimize, select three columns and reopen Explanation | The regular rail and Columns menu work. Entry 3 returns |
| Two problems with different capture counts | Switch through History | Each problem restores its own position, code, reading anchor and capture count |
| A screenshot with new constraints and a code change | Receive the same capture twice | One answer covers both changes without asking for clarification |
| Word Search II statement, overlapping example and constraints | Upload out of order, then repeat one | One problem includes all three sections once. No follow-up is invented |
| A cropped screenshot | Open its answer | The answer qualifies uncertain conclusions. RCA retains the source |
| Three approaches and answers 4–6 | Ask again from 4 and receive a successful answer | Entries 1–4 remain. The new answer occupies 5. Original 5–6 remain available in both RCA and History |
| The same request pending, failed or cancelled | Revisit the later entries | The original 5–6 are still reachable |
| A question asked about Python before switching solutions | Open its answer | The answer refers to the solution version and steps at the time of asking |

On a propped-up iPhone, count presses from idle, check reach and contrast, and record menu opening and dismissal. Compare native motion with Apple Notes [view choices](https://mobbin.com/flows/818e7fc8-d1ce-4a4d-a255-5c5e6639b825?tab=screens) and [recent notes](https://mobbin.com/flows/202f37ab-e3b4-4351-955f-e6a1f4bce6b8?tab=screens).

## Out of scope

Manual editing, caret placement, keyboard input, execution, test output, permanent panels that reserve code space and first-version symbol interactions. A worked trace can illustrate values without executing code.

## Interview checkpoint

The December 28–29 reviews settled progressive rendering, explicit capture contexts, path totals, step-specific History icons, the shared Focus choice and independent import visibility. Earlier proposals for a capture pause, separate fork picker, unread badge and toolbar-only dimming are retired.

The Word Ladder II playback demonstrated 6/6 → 6/7 → 7/7 and a fork from 6. The later Focus and import changes were checked through Figma bindings and visual exports. Repeat those checks in interactive playback and on device. The prepared prototype does not establish that live RCA processing handles concurrent arrivals.

The December 27 review settled the right rail, horizontal entry controls and stationary first column. In the Figma player the 12 pt Word Ladder II example kept its wrap and column break, and scrolling exposed the continuation. A separate comparison checked 1,104 paired layouts for matching text, first-column origin and line height, and a scrollable continuation. Native animation and scroll restoration still need device verification.

## Further notes

The [glossary](../../../GLOSSARY.md) defines the terms. The prototype uses precomputed examples. The fallback when a view lacks a matching step remains open.
