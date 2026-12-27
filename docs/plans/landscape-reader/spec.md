# Landscape code reader

Design record from seven interview rounds and the subsequent prototype reviews. Open the [current Explanation prototype](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=279-27103&scaling=scale-down&hide-ui=1) at Word Ladder II entry 3. Tap Minimize to see the two-column reader. The prototype uses prepared examples. This plan describes the intended product.

## Problem statement

A learner props an iPhone 13 Pro sideways and reaches up from the bottom corners with both index fingers. They often look elsewhere between glances. When they look back, they need to recognize the question, see the answer and connect it to the relevant lines without hunting for their place. They want to see as much code as possible, navigate without losing their place and get another presentation or explanation without leaving the code.

## Solution

Use the full 844 × 390 pt landscape viewport, respecting the notch and corners. In the reading layout, the vertical glass toolbar sits on the right and a horizontal minimap floats at the bottom right. Only the toolbar dims during code interaction. Its buttons stay available.

Open Explanation to compare solutions and revisit follow-ups alongside their code. The naive entry establishes the problem. Later entries lead with the optimization question or the full follow-up. One pair of arrows moves through all of them. History inside Explanation switches problems and resumes individual paths. At a split, Next continues the original discussion. The adjacent fork button offers alternatives for the next question.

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

- Preserve a visible implementation as a separate captured solution. Assess it for correctness and potential issues alongside generated alternatives. When only a statement is present, the reading layout can show the recommended generated solution. Opening Explanation for the first time starts the comparison at the naive approach.
- Proposed capture grouping for the first trial. Bind each screenshot to its capture time, problem, path and entry. Match the title, signature, overlapping text, examples and code against previous captures. Treat timing as supporting evidence only. Ignore duplicates and scrolling over known material. Stitch overlapping sections in document order, preserving indentation and the original images. Compare edits in capture order, even when uploads arrive late.
- Combine related captures after a short pause. New examples and constraints enrich the same problem. A distinct prompt starts another problem. An explicit question or meaningful implementation change produces one answer for the related set. Keep uncertain context in RCA without guessing a question, merging unrelated code or prompting for clarification.
- Trial automatic grouping first. If corrections prove necessary, expose optional **Add context** and **Ask** actions on the capture in RCA. Add context attaches evidence without submitting a question. Ask submits the combined evidence once. Keep mode switches off the reader.
- Work from the available evidence. State assumptions that affect the answer in the explanation. Leave missing constraints unknown and qualify correctness when the capture is incomplete.
- Keep the original screenshot, detected changes and detailed assumptions in RCA chat. Include any assumption that affects the result directly in the answer.
- Treat questions from screenshots, audio and RCA chat identically. Associate each with the problem, solution version and relevant algorithm steps at the time of asking. Opening an answer restores the context in which the learner asked, even if they have since changed views.
- Generate the content once. The reader and regular RCA chat each present it in their own layout, including the problem, code, complexity analysis, questions, answers, changes and traces.
- Break down the problem statement, including the inputs, expected output and constraints visible in the capture. Offer up to three distinct solutions, from brute force through standard and advanced optimizations where applicable. Explain what each optimization changes and why.
- Provide plain Python 3 and structured pseudocode for each solution. Defer typed Python. Give each solution its own time and space complexity analysis in Big O and explain the contributing operations.

### One numbered sequence

Each path through a problem has its own numbered Explanation. Start with the available generated approaches in increasing order of optimization. Give the naive solution position 1, then include standard and advanced optimizations only where they are distinct. Append one entry per completed follow-up in order. With two approaches the first answer is 3. With three it is 4. A captured attempt stays distinct from the generated approaches.

The position answers “where am I on this path?” A trace can add a position without changing the code. A clarity rewrite creates a revision that preserves behavior. A requested change such as adding a cache can change behavior. Keep the corresponding Python, pseudocode, comment levels and complexity analysis together. Changing the presentation never adds a position. See [ADR 0003](../../adr/0003-number-explanations-within-a-problem.md).

### Opening and navigating Explanation

1. Tap **?** for the problem statement, solution explanations and follow-ups. On first open, show the naive solution. On return, restore the selected entry. There is no separate statement icon, lightbulb or answer options menu.
2. Replace the reading toolbar and minimap with Explanation controls. Use two flush panes on one continuous background, with no dark gutter, divider or rounded inner corners. Show one column of code on the left and the explanation on the right by default. Allow the preferred side in User Settings. Scroll the two panes independently.
3. Start the naive entry at the condensed problem and each later entry at its question. Use the same [answer structure](#answer-structure) for generated approaches, follow-ups, rewrites and traces.
4. Stack History, Focus or Full code when available, and Minimize on the lower right edge. Minimize occupies the default **?** position. Keep Previous, the current position and Next together horizontally along the bottom, immediately left of the rail. At a split, attach the fork button to Next. Disable Previous at the first entry and Next at the last. Changing entries brings the new explanation back to the top. The arrows move one entry per press. Shared entries show only the current position. Fork entries show their own position and total. On a fork, replace the History clock with a single fork icon in the same button.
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

Choose the smallest set of operations that explains the entry. Mark decisive lines at the leading edge and give supporting context a lighter background so the reader can distinguish them at a glance. Link the explanation to logical steps in both views before wrapping or splitting code into columns. A text match on a loop or variable name cannot establish relevance.

| Entry | Highlight | Why |
| --- | --- | --- |
| Naive | Initial path, first successful depth and path copy | These show what gets copied and why only shortest paths survive |
| Optimized | Creation of `parents`, recording each predecessor and reading those links during reconstruction | Together they explain how one queued word preserves multiple paths |
| Further optimized | Neighbor generation and the set membership test | This is where the dictionary scan is replaced |
| Follow-up about removal | Level retirement, membership and saved link, with a comment explaining why both parents get a turn | The code answers the question without requiring the pane to stay open |

An explanatory answer can attach comments to those operations without changing the executable solution. Highlight the added comments with the relevant lines. Hidden suppresses comments while preserving code highlights. Recompute the highlighted ranges after reflow, language changes and density changes.

### Focus and Full code

- Always show the complete naive implementation. Replace its mode toggle with a passive Naive label. Remember the last mode used on other entries and restore it on leaving the baseline. Optimizations and follow-ups share two modes. The button names the action. In Full code, press **Focus**. In Focus, press **Full code**. Carry the chosen mode across Previous and Next, including the transition from the last optimization to the first follow-up.
- Focus highlights the relevant operations, keeps useful surrounding lines and marks omitted sections with ellipses. Use the same control for all surrounding code together. Full code restores the complete implementation with the relevant lines still highlighted.
- When new breaks are needed, reflow at the current font size, line height and visual indentation. Preserve the code view, comment length, guides and scope shading. Opening Explanation, toggling focus and changing entries must not reset preferences or shrink code to fit. Wrap at word or expression boundaries and scroll when needed.
- Restore the corresponding algorithm step when the available width changes. Keep each solution’s anchor separate from the shared choice of mode. See [ADR 0001](../../adr/0001-preserve-reading-position-across-code-views.md).

### Answer arrival and conversation history

- The badge on **?** counts unread follow-up answers for the current problem on its active path. Generated approaches never contribute. Hide the badge at zero. Keep the count legible on the question mark while the toolbar is translucent.
- A completed answer adds an entry without selecting it. Leave the current layout, code, focus and both scroll positions alone, even with a menu or Explanation open. Count the answer as read only on its first visit. Opening an approach, minimizing, changing mode or revisiting a read entry cannot clear another answer.
- Each problem has one root RCA conversation. Asking from an earlier entry forks at the corresponding completed turn with that entry’s solution version and steps. On success, keep the generated approaches and the shared follow-up prefix, then append the new answer. Keep both paths available in RCA and in Explanation. Pending, failed or cancelled requests leave the current sequence intact. See [ADR 0002](../../adr/0002-linear-reader-history-and-rca-forks.md).

### One reader for every problem

Word Ladder II, LRU Cache, Sudoku Solver and Earliest full connection share the same controls and the same History list. Only the content, available entries, saved reading state and layout choices vary. Even a long Sudoku solution uses the regular Columns menu. A problem never introduces its own toolbar.

History stays in Explanation when changing problems. Open entry 1 on a first visit. Later visits restore the last active path and entry for that problem. A newly created fork begins at its first distinct answer.

### Choosing a continuation

- From code, tap **? → History → a problem**. History replaces the explanation pane and keeps the code visible. Start with only the active problem expanded. An inactive problem with forks shows its title and a down chevron. Tap anywhere on that row to reveal the branches without changing the current problem, code, reading position or read status. The up chevron collapses the branches. Dismissing History discards the preview. Problems without forks open directly.
- In the expanded row, connect the problem title to Original and each fork. Show the stable label and full initiating question. Mark the active problem at its left edge and tint only the active branch. Reserve the right edge of the title for the disclosure chevron. Keep entry ranges, position counters and per-branch arrows out of History. Let the list scroll behind a floating bottom-right × with a 44 pt tap target. Keep the final row readable and tappable without reserving a footer. The expanded problem title resumes the last active entry. Give Original and each fork separate tap targets covering their entire cards. Resume the selected path’s last distinct entry, falling back to its first distinct answer when the saved position is shared or absent. Omit individual revisions. Dismiss without moving either pane.
- At a split, group the standard Next chevron and destination number with the fork icon in a single split button. Separate the two tap targets with a vertical rule. At 3, the arrow goes straight to Original 4 even after returning from Fork 1. The fork button opens the choices for 4. Pair each stable label with the full question that first diverged. Tint the selected card and show a checkmark in its top corner. Use the same floating × as History at the same screen position. Let rows grow to fit the question. Keep the picker scrollable for longer questions. Choosing a row opens its first distinct answer. Closing the menu leaves the current entry unchanged.
- On later answers remove the fork button. The single fork icon opens History, just as the clock does on Original. Switch directly in History or use Previous to return to the split. Read status belongs to the answer, so a shared answer is read across paths.

### Word Ladder II prototype

The naive entry asks for all shortest chains between a start and end word. Each move changes one letter and must produce a dictionary word. Return an empty list if no chain exists. The example uses `hit` and `cog`. The reader starts with three unread follow-ups. The example below assumes one forward pass.

| Position | What to look for | Unread after opening |
| --- | --- | --- |
| 1 | Naive search copies complete paths and scans remaining words. | 3 |
| 2 | Optimized search stores parent links and reconstructs paths at the end. | 3 |
| 3 | Further optimized search generates one-letter neighbors and checks set membership. | 3 |
| 4 / 6 | Why would removing `cog` as soon as `dog` finds it lose the shortest path through `log`? The diagram shows both parents. | 2 |
| 5 / 6 | A clarity rewrite separates candidate generation from the explicit skip condition. | 1 |
| 6 / 6 | A trace shows how one queued word retains two parents and yields two shortest paths. | 0 |

Entry 3 offers two continuations. **Original** retains the original six entries above. **Fork 1** shares entries 1–3, then changes the requested output. Entry 4 of 5 counts the shortest routes without reconstructing them. Both dog and log contribute one route to cog, so the result is 2. Entry 5 of 5 keeps the count and records one predecessor per word to return a sample route. Neither answer consumes the original path’s unread answers.

The Figma walkthrough demonstrates prepared answers, numbering, read status and persistent highlights. It approximates scrolling with pointer and drag interactions. Verify continuous scroll behavior on a device. Live screenshot analysis, audio, inference, delivery and RCA synchronization remain implementation work.

The Word Ladder II prototype supports four tap destinations on its horizontal minimap. In the Figma player, selecting the last section in a single column brought `return build(end)` into view. Selecting the first returned to the start. Changing the font size updated the code while the menu stayed open. Continuous minimap scrubbing remains planned. The four sections describe this example only.

### Reading and navigation

- Keep frequent actions reachable from the bottom corners. The four reorderable controls are User Settings, Code view, Columns and Explanation. History lives inside Explanation. The gear opens the sole separate preferences screen. Code view (`</>`) is the single entry point for language, font size, indentation and comment density. Place each label beside its choices in a compact row with 44 pt tap targets. Select an approach in Explanation.
- Tapping, dragging or scrolling code makes only the toolbar translucent. Repeated taps never toggle control visibility. Keep the minimap, highlights and code at their existing opacity and position relative to their content. Touching the toolbar restores its opacity and performs the selected action in the same press. Menu selections, dismissal and layout transitions return to an opaque toolbar. These actions never count as code touches.
- Apply each change immediately to the current solution. Keep Code view open for successive adjustments. A tap outside dismisses the menu without activating the code underneath. Full-screen User Settings uses a compact close icon. Neither action saves or cancels pending edits because each choice is already in effect. There is no Done button.
- Opening Explanation replaces the reading controls with its own fixed navigation. Scrolling either pane leaves that navigation visible.

| Action | What changes | What stays the same |
| --- | --- | --- |
| Adjust language, font, indentation, density or columns | Reflow the code and update the minimap | The anchored step, selected answer and personal defaults |
| Jump with the minimap | Locate the target in the current code | The solution version, answer, mode, highlights and unread count |
| Choose Previous or Next in Explanation | Select the adjacent entry and its code focus | The current problem |
| Choose a problem in History | Restore its last active path, saved entry, focus and both scroll positions | The state of the path just left |

### Minimap navigation
- A single column scrolls vertically. Multiple columns advance one column at a time, retaining overlap. Horizontal swipes over code and vertical swipes on the rail are shortcuts. Leave extra travel at the end so text clears the overlays.
- Float the translucent minimap in the lower right without reserving space in the code layout. Bottom shows miniature columns of upright code in reading order. Left and Right use vertical maps. Off leaves direct scrolling and swiping available. Omit paging arrows and a separate progress indicator in every placement.
- A tap locates a region in the selected code. Scroll to it in a single column or bring the corresponding column into view in a multi-column layout. If the region is already visible, indicate it in place. Keep the destination cue distinct from the explanation’s highlights. Map interaction leaves the toolbar opaque.
- For continuous scrubbing, enlarge the map slightly during contact and track the destination as the finger moves. Verify this on a device separately from the prototype’s tap destinations.
- Restore the first fully visible line through the corresponding step and briefly indicate the relocated block. When that cue fades, retain the selected entry’s highlights. See the [reading-state decision](../../adr/0001-preserve-reading-position-across-code-views.md).

### Typography and layout

- Start at 11 pt with 1.2× line height and two spaces of visual indentation. Code view changes font size and indentation, including four spaces. Copying preserves the underlying source. Temporary magnification must preserve layout and position.
- Offer Auto and one, two or three columns. Auto favors a complete solution with the fewest wraps. Otherwise maximize visible source lines while penalizing wrapping. Prefer two columns when comparable. Auto chooses an existing column count. Use exactly the manual layout for that count, including margins, toolbar clearance, line height, font size, indentation, comments and reading anchor.
- Break at arguments, operators and collection boundaries. Keep short functions together, avoid stranded declarations and label continued scopes. Widths may vary roughly 20% if that materially reduces wrapping. Hold widths stable during navigation.
- Offer Hidden, Short, Medium and Long comments. Default to Medium so each major operation explains its purpose even with Explanation minimized. Short gives brief cues and Long adds rationale and edge cases. Change the actual explanation length and omit hidden comments entirely. Keep step explanations in the code comments.

### Content and preferences

- Structure pseudocode around ALGORITHM or DATA STRUCTURE, named functions, uppercase control flow, explicit END markers, `<-` assignment and `//` comments. Preserve operations and edge cases. Give closing keywords lower emphasis.
- User Settings holds personal defaults, themes (Dark, OLED, Light), placement and reading aids. Enable indentation guides, subtle scope shading, paired bracket colors, semantic colors, sticky scope labels, smart breaks and compact blank lines by default. Line numbers start off. Reclaim their gutter and recompute Auto when disabled.
- Use neutral adaptive glass. The menu takes over the trigger area and collapses back on dismissal. Evaluate native Expo UI menus on iOS 26 against the [Apple toolbar demonstration](https://developer.apple.com/videos/play/wwdc2025/323/?time=447). An exact transition from a custom vertical rail still needs device verification.

## Testing decisions

Test the visible reader and its saved state. Use the existing editor preference and native header flows as precedents. Keep EarliestFullConnection and MaxElementUnionFind. Use Word Ladder II and LRU Cache for longer examples.

| Given | When | Then |
| --- | --- | --- |
| A reader at path halving in Find | Switch to pseudocode and change indentation | The same step remains visible and the source is unchanged |
| A saved solution and an unseen implementation of the same problem | Open the alternative, then return | The alternative starts at personal defaults and a closed Explanation pane. The original restores its own state |
| A short function followed by another | Select one column | The next function follows immediately and vertical scrolling reaches the end |
| A minimized full follow-up | Switch through one, two, three columns and Auto | The same answer visibly reflows at each width with no fixed overlay obscuring it. Its comments, selected language and code focus remain associated with the same steps |
| Medium comments on a follow-up | Select Hidden, then Long | The explanation comments disappear and return with more detail. Highlights still match the operations |
| A generated approach | Scroll through its explanation | The code walkthrough precedes the time and space analysis. No external problem link appears |
| Three visible columns | Advance once | Two columns remain in view |
| Word Ladder II entry 2 | Switch from two columns to Auto | The same lines occupy the same positions and the right edge stays clear of the toolbar |
| A minimized follow-up | Tap the final section of the bottom map | The reader locates the last part of the selected code without changing versions. No paging arrows appear |
| The current solution at 11 pt | Select 12 pt and Long, tap outside, then reopen Code view | Both changes appear immediately and remain selected. Dismissal leaves the toolbar opaque and personal defaults unchanged |
| A minimap jump followed by a change of language and column count | Locate the same algorithm step | The map matches the reflowed code and the answer number and unread count are unchanged |
| All code already visible | Tap a map section | A destination cue appears without pushing other lines off screen or clearing the code focus |
| Minimap set to Off | Scroll or swipe, then open Explanation | Direct navigation still works. Only Explanation has Previous and Next arrows |
| A visible right-hand minimap | Select Bottom, then tap code twice | The horizontal map stays visible and only the toolbar dims |
| A reader with a minimap | Scroll vertically or swipe between columns | The minimap stays visible. The toolbar becomes translucent and stays usable |
| The last code block | Advance to the end | No text is trapped behind the controls |
| A translucent toolbar and three unread answers | Press **?** once | The badge is legible before the press. The condensed problem opens immediately without the sidebar. All three follow-ups remain unread |
| Friendship entry 2 and Word Ladder entry 4 | Inspect each at 844 × 390 pt | Both start with the question, answer, example and takeaway in that order. No heading precedes the question. The decisive merge or both paths are visible above the controls |
| Two generated approaches | Receive the first follow-up | It becomes entry 3 and the current position stays unchanged |
| The naive entry | Open Explanation | The problem, rules and expected output precede the approach. Full code is visible and there is no Focus button |
| Entry 2 in Focus | Go back to 1, then forward to 2 | Entry 1 shows all code. Entry 2 resumes Focus |
| An optimized entry | Open Code view, switch to pseudocode and tap outside | The sheet stays available for further changes until dismissal. Only the language changes. The toolbar returns opaque and the entry stays selected |
| A customized rail | Reset order | Four distinct actions return, with one Code view button and no duplicate font control |
| Any menu | Choose an option and dismiss the menu | The toolbar is opaque on return. Only code interaction dims it |
| A short answer | Inspect the area above navigation | Supporting detail follows the example without a fixed-height blank spacer |
| Word Ladder entry 2 through 6 | Toggle the mode twice | The same version and question remain selected. Only surrounding code changes |
| Focus on entry 3 | Advance to 4, switch to Full code and go back | Entry 4 opens focused. Entry 3 returns in Full code |
| 12 pt, four spaces, pseudocode and hidden comments | Open Explanation and switch versions | Both modes preserve those settings and keep the last line reachable |
| Word Ladder II entry 3, Full code, two columns, Python 3, 12 pt, four spaces, Medium comments | Minimize and reopen twice from the same spot | The comment wraps before “advancing.” in both views. The first column ends at `return next_level`. Neither the text nor its highlights move. There is no dark strip between panes |
| The same entry with Explanation open | Scroll the code past `return next_level` | `def build` follows in reading order. Scrolling reaches the final return while the answer stays put |
| A shared entry with a fork | Inspect the controls and choose Next | Previous and Next stay horizontal. The fork control adjoins Next, which continues Original. History and Minimize stay on the right |
| A question spanning several lines | Scroll the answer, then the code | Neither pane moves the other. The controls stay reachable and the whole question is readable |
| Entry 4 scrolled to its end | Advance to 5 | The next explanation starts at the first line of the new question |
| Entry 4 in Full code | Minimize, change columns and wait for the anchor cue to fade | The removal and parent-recording lines remain highlighted in the full implementation. Reopening restores entry 4 and its mode |
| Two entries that use identical code but address different steps | Change entries and minimize | The visible highlights belong to the selected answer even though the solution version is unchanged |
| A rewrite selected on entry 5 | Minimize and reopen | The reader retains the rewrite. Explanation returns to entry 5 |
| Three unread answers | Visit 4 twice, then 5 and 6 | The count falls to two only once, then one, then the badge disappears |
| Both panes scrolled | An answer arrives | The total grows without navigating or moving either pane. The unread count is visible on return to the reader |
| Two long questions that differ only at the end | Open the fork menu at the split | The distinguishing words remain readable. The counter keeps the same width and fork label across entries |
| Entry 3 with two continuations | Choose Fork 1 at 4, then Previous, then Next | Return to shared 3 and then open Original 4 directly. The path total appears only after the split |
| Counting fork at 5 | Minimize and reopen Explanation | The code still returns a count and one sample path. The original remains available at 3 |
| Original 5 / 6, fork unseen | Tap the question text in Fork 1 in History, advance to 5, then tap Original in History | Open Fork 1 at 4 / 5 and restore Original at 5 / 6. Selecting Fork 1 again restores 5 / 5 |
| Both paths continue from 3 | Open History at 4 and 5 on each path | History shows Original and Fork 1 under Word Ladder II and highlights the current branch once. Show the fork icon alone on fork entries and the clock alone on Original. Previous returns to 3 where the fork button is available |
| A later answer exists | Ask from an earlier turn and cancel | No empty fork appears and the later answer is still reachable |
| Word Ladder at 2, LRU Cache unseen | Choose LRU Cache, advance to 3, expand Word Ladder and tap its title, then reopen LRU Cache | Explanation stays open at 1, 2 and 3 on the respective switches |
| Fork 1 at 5 | Open Sudoku, reopen History and expand Word Ladder II | All five problems fit before expansion. Sudoku stays selected and visible until a path is chosen |
| History scrolled or path picker open | Tap the floating × at the bottom right | Both menus dismiss from the same location without moving the reader or changing paths |
| Sudoku active, Word Ladder II expanded | Close and reopen History | Word Ladder II is collapsed. Expand it and choose Fork 1 to resume its saved entry |
| Sudoku at 3 | Minimize, select three columns and reopen Explanation | The regular rail and Columns menu work. Entry 3 returns |
| Two problems with different unread counts | Switch through History | Each problem restores its own position, code, reading anchor and unread count |
| A screenshot with new constraints and a code change | Receive the same capture twice | One answer covers both changes without asking for clarification |
| Word Search II statement, overlapping example and constraints | Upload out of order, then repeat one | One problem includes all three sections once. No follow-up is invented |
| A cropped screenshot | Open its answer | The answer qualifies uncertain conclusions. RCA retains the source |
| Three approaches and answers 4–6 | Ask again from 4 and receive a successful answer | Entries 1–4 remain. The new answer occupies 5. RCA retains the former 5–6 |
| The same request pending, failed or cancelled | Revisit the later entries | The original 5–6 are still reachable |
| A question asked about Python before switching solutions | Open its answer | The answer refers to the solution version and steps at the time of asking |

On a propped-up iPhone, count presses from idle, check reach and contrast, and record menu opening and dismissal. Compare native motion with Apple Notes [view choices](https://mobbin.com/flows/818e7fc8-d1ce-4a4d-a255-5c5e6639b825?tab=screens) and [recent notes](https://mobbin.com/flows/202f37ab-e3b4-4351-955f-e6a1f4bce6b8?tab=screens).

## Out of scope

Manual editing, caret placement, keyboard input, execution, test output, permanent sidebars and first-version symbol interactions. A worked trace can illustrate values without executing code.

## Interview checkpoint

The initial rounds settled capture analysis and RCA forks. The subsequent landscape reviews consolidated the problem statement, approach comparisons and follow-ups into Explanation. This replaces the earlier separate brief, waiting queue, edge glow and undo menu. Later reviews settled the question-first order, persistent code focus and toolbar-only dimming. An earlier review removed confirmation from menus and replaced code paging arrows with the minimap. Explanation keeps its own Previous and Next actions. [ADR 0001](../../adr/0001-preserve-reading-position-across-code-views.md) records why these controls affect different parts of reader state.

The December 27 review settled the right rail, horizontal entry controls and stationary first column. In the Figma player the 12 pt Word Ladder II example kept its wrap and column break, and scrolling exposed the continuation. A separate comparison checked 1,104 paired layouts for matching text, first-column origin and line height, and a scrollable continuation. Native animation and scroll restoration still need device verification.

## Further notes

The [glossary](../../../GLOSSARY.md) defines the terms. The prototype uses precomputed examples. The fallback when a view lacks a matching step remains open.
