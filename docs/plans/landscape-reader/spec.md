# Landscape code reader

Design record from seven interview rounds and the subsequent prototype reviews. Open the [Word Ladder II reader](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=69-21146&scaling=scale-down&hide-ui=1) or go straight to [Explanation](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=69-21182&scaling=scale-down&hide-ui=1). The prototype uses prepared examples. This plan describes the intended product.

## Problem statement

A learner props an iPhone 13 Pro sideways and reaches up from the bottom corners with both index fingers. Their first priority is to understand a solution at a glance. They want to see as much code as possible, navigate without losing their place and get another presentation or explanation without leaving the code.

## Solution

Use the full 844 × 390 pt landscape viewport, respecting the notch and corners. In the reading layout, the vertical glass toolbar sits on the right, the minimap floats beside it and the arrows sit at the bottom right. The question mark stays available when the rest of the controls are hidden.

Open Explanation to read the simplified problem statement, compare solutions and revisit follow-ups alongside their code. One pair of arrows moves through all of them. The clock opens problem history. Only Older and Newer switch problems.

## User stories

1. As a learner, I want new solutions to open in plain Python 3 so I can read without annotation overhead.
2. As a learner, I want Python 3 and structured pseudocode at the same algorithm step so I can compare representations.
3. As a learner, I want the problem statement alongside each approach so I can compare the approaches and their costs.
4. As a reader, I want automatic columns and manual overrides so long expressions remain legible.
5. As a reader, I want to fit a complete solution temporarily and return to my place.
6. As a reader, I want a continuous single column so the next function fills available vertical space.
7. As a reader, I want to preview typography on the current solution before closing the menu.
8. As a reader, I want to move or hide the minimap and reveal the last line underneath any floating controls.
9. As a reader using either index finger, I want every routine action available through buttons in three presses or fewer.
10. As a returning learner, I want independent state for each implementation and personal defaults for unseen solutions.
11. As a learner, I want AI to interpret a screenshot of a problem and any visible code so I can study the task and compare solutions.
12. As a learner, I want to ask a follow-up through a change in a subsequent screenshot, audio or RCA chat and read the answer alongside the relevant code.
13. As a learner, I want the same generated material available as context in regular RCA chat so I can continue the discussion there.
14. As a learner, I want to see exactly which question an explanation answers, identify the relevant code at a glance and move between versions without opening a menu.

## Implementation decisions

### Analysis and follow-ups

- Preserve a visible implementation as a separate captured solution. Assess it for correctness and potential issues alongside generated alternatives. When only a statement is present, the reading layout can show the recommended generated solution. Opening Explanation for the first time starts the comparison at the naive approach.
- Ignore duplicate captures. Each meaningful subsequent screenshot produces one answer covering all changes together. Never ask the learner to clarify a capture.
- Work from the available evidence. State assumptions that affect the answer in the explanation. Leave missing constraints unknown and qualify correctness when the capture is incomplete.
- Keep the original screenshot, detected changes and detailed assumptions in RCA chat. Include any assumption that affects the result directly in the answer.
- Treat questions from screenshots, audio and RCA chat identically. Associate each with the problem, solution version and relevant algorithm steps at the time of asking. Opening an answer restores the context in which the learner asked, even if they have since changed views.
- Generate the content once. The reader and regular RCA chat each present it in their own layout, including the problem, code, complexity analysis, questions, answers, changes and traces.
- Break down the problem statement, including the inputs, expected output and constraints visible in the capture. Offer up to three distinct solutions, from brute force through standard and advanced optimizations where applicable. Explain what each optimization changes and why.
- Provide plain Python 3 and structured pseudocode for each solution. Defer typed Python. Give each solution its own time and space complexity analysis in Big O and explain the contributing operations.

### One numbered sequence

Each problem has a separate Explanation. Start with the available generated approaches in increasing order of optimization. Give the naive solution position 1, then include standard and advanced optimizations only where they are distinct. Append one entry per completed follow-up in order. With two approaches the first answer is 3. With three it is 4. A captured attempt stays distinct from the generated approaches.

The position answers “where am I in this problem?” A trace can add a position without changing the code. A clarity rewrite creates a revision that preserves behavior. A requested change such as adding a cache can change behavior. Keep the corresponding Python, pseudocode, comment levels and complexity analysis together. Changing the presentation never adds a position. See [ADR 0003](../../adr/0003-number-explanations-within-a-problem.md).

### Opening and navigating Explanation

1. Tap **?** for the problem statement, solution explanations and follow-ups. On first open, show the naive solution. On return, restore the selected entry. There is no separate statement icon, lightbulb or answer options menu.
2. Hide the sidebar and minimap. Use equal, flush panes with a square seam. Show one column of code on the left and the explanation on the right by default. Allow the preferred side in User Settings. Scroll the two panes independently.
3. Start the explanation pane with a compact problem title and simplified statement. Preserve access to the original problem when available. Describe the selected approach, why it works, what it improves and its time and space costs. For a follow-up, show the complete question in a distinct color beside a vertical accent, followed directly by its answer. Let long questions wrap and scroll with the answer.
4. Keep Previous, the current position and total, Next, the code mode toggle and Minimize fixed near the bottom right. Disable Previous at the first entry and Next at the last. Changing entries brings the new explanation back to its problem summary. The arrows move one entry per press.
5. Minimize to return to the reading layout with the selected code and anchor. The same question mark reopens Explanation. Returning to a follow-up rewrite must keep the rewritten code.

### Focus and Full code

- Give every approach and follow-up the same two modes. The button names the action. In Full code, press **Focus**. In Focus, press **Full code**. Carry the chosen mode across Previous and Next, including the transition from the last optimization to the first follow-up.
- Focus highlights the relevant operations, keeps useful surrounding lines and marks omitted sections with ellipses. Use the same control for all surrounding code together. Full code restores the complete implementation with the relevant lines still highlighted.
- Reflow at the current font size, line height and visual indentation. Preserve the code view, comment length, guides and scope shading. Opening Explanation, toggling focus and changing entries must not reset preferences or shrink code to fit. Wrap at word or expression boundaries and scroll when needed.
- Restore the corresponding algorithm step when the available width changes. Keep each solution’s anchor separate from the shared choice of mode. See [ADR 0001](../../adr/0001-preserve-reading-position-across-code-views.md).

### Answer arrival and conversation history

- The badge on **?** counts unread follow-up answers for the current problem on its active path. Generated approaches never contribute. Hide the badge at zero. Keep it on the icon when the other reading controls are hidden.
- A completed answer adds an entry without selecting it. Leave the current layout, code, focus and both scroll positions alone, even with a menu or Explanation open. Count the answer as read only on its first visit. Opening an approach, minimizing, changing mode or revisiting a read entry cannot clear another answer.
- Each problem has one root RCA conversation. Asking from an earlier entry forks at the corresponding completed turn with that entry’s solution version and steps. On success, keep the generated approaches and the shared follow-up prefix, then append the new answer. Only RCA chat offers the abandoned path. Pending, failed or cancelled requests leave the current sequence intact. See [ADR 0002](../../adr/0002-linear-reader-history-and-rca-forks.md).

### Word Ladder II prototype

The example asks for every shortest chain from `hit` to `cog`, changing one letter at a time through dictionary words. The reader starts with three unread follow-ups. The example below assumes one forward pass.

| Position | What to look for | Unread after opening |
| --- | --- | --- |
| 1 / 6 | Naive search copies complete paths and scans remaining words. | 3 |
| 2 / 6 | Standard search stores parent links and reconstructs paths at the end. | 3 |
| 3 / 6 | Optimized search generates one-letter neighbors and checks set membership. | 3 |
| 4 / 6 | Why would removing `cog` as soon as `dog` finds it lose the shortest path through `log`? The diagram shows both parents. | 2 |
| 5 / 6 | A clarity rewrite extracts neighbor generation and makes the skip condition explicit. | 1 |
| 6 / 6 | A trace shows how one queued word retains two parents and yields two shortest paths. | 0 |

The walkthrough demonstrates prepared answers, numbering and read status. Live screenshot analysis, audio, inference, delivery and RCA synchronization remain implementation work.

### Reading and navigation

- Keep frequent actions reachable from the bottom corners. The reorderable rail offers User Settings, Aa, code view, columns, problem history and Explanation. The gear opens the sole separate preferences screen.
- Tap code to hide or restore the reading controls except **?**. Keep the reading position stable behind adjustment menus, apply choices immediately and use Done to close them. Count any wake tap in the three-press budget for a routine action.

- A single column scrolls vertically. Its arrows move roughly 80% of a viewport. Multiple columns advance one column at a time, retaining overlap. Horizontal swipes over code and vertical swipes on the rail are shortcuts. Leave extra travel at the end so text clears the overlays.
- The translucent minimap shows the whole solution and visible region. Allow broad jumps and scrubbing, slightly enlarging it while active. Default to the right beside the controls. Offer left, horizontal bottom and off. No separate reading-progress indicator.
- Restore the first fully visible line through the corresponding step and briefly highlight the relocated block. See the [reading-state decision](../../adr/0001-preserve-reading-position-across-code-views.md).

### Typography and layout

- Start at 11 pt with 1.2× line height and two spaces of visual indentation. Aa changes font size and indentation, including four spaces. Copying preserves the underlying source. Temporary magnification must preserve layout and position.
- Offer Auto and one, two or three columns. Auto favors a complete solution with the fewest wraps. Otherwise maximize visible source lines while penalizing wrapping. Prefer two columns when comparable. Auto can shrink by up to 1 pt when choosing the initial reading layout if the size is adjustable. Keep that effective size when opening Explanation.
- Break at arguments, operators and collection boundaries. Keep short functions together, avoid stranded declarations and label continued scopes. Widths may vary roughly 20% if that materially reduces wrapping. Hold widths stable during navigation.
- Fit Solution reflows across the available height, hides controls and restores the previous layout on exit. Avoid proportionally shrinking fixed pages into the top half of the screen.
- Offer Short, Long and Hidden comments. Default to Short. Change the actual explanation length and omit hidden comments entirely. Keep step explanations in the code comments.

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
| Three visible columns | Advance once | Two columns remain in view |
| Long Union-Find expressions | Enter Fit Solution and exit | The available height is used and the previous anchor and layout return |
| A visible right-hand minimap | Select Bottom, then tap code twice | The horizontal map hides and returns with the other controls |
| The last code block | Advance to the end | No text is trapped behind the controls |
| Hidden reading controls and three unread answers | Press **?** | The badge is visible before opening. The naive solution opens with the simplified statement and no sidebar. All three follow-ups remain unread |
| Two generated approaches | Receive the first follow-up | It becomes entry 3 and the current position stays unchanged |
| One of the six Word Ladder entries | Toggle the mode twice | The same version and question remain selected. Only surrounding code changes |
| Focus on entry 3 | Advance to 4, switch to Full code and go back | Entry 4 opens focused. Entry 3 returns in Full code |
| 12 pt, four spaces, pseudocode and hidden comments | Open Explanation and switch versions | Both modes preserve those settings and keep the last line reachable |
| A question spanning several lines | Scroll the answer, then the code | Neither pane moves the other. The controls stay reachable and the whole question is readable |
| Entry 4 scrolled to its end | Advance to 5 | The next explanation starts at the problem summary and shows the new question |
| A rewrite selected on entry 5 | Minimize and reopen | The reader retains the rewrite. Explanation returns to entry 5 |
| Three unread answers | Visit 4 twice, then 5 and 6 | The count falls to two only once, then one, then the badge disappears |
| Both panes scrolled | An answer arrives | The total grows without navigating or moving either pane. The unread count is visible on return to the reader |
| Two problems with different unread counts | Switch with Older and Newer | Each problem restores its own position, code, reading anchor and unread count |
| A screenshot with new constraints and a code change | Receive the same capture twice | One answer covers both changes without asking for clarification |
| A cropped screenshot | Open its answer | The answer qualifies uncertain conclusions. RCA retains the source |
| Three approaches and answers 4–6 | Ask again from 4 and receive a successful answer | Entries 1–4 remain. The new answer occupies 5. RCA retains the former 5–6 |
| The same request pending, failed or cancelled | Revisit the later entries | The original 5–6 are still reachable |
| A question asked about Python before switching solutions | Open its answer | The answer refers to the solution version and steps at the time of asking |

On a propped-up iPhone, count presses from idle, check reach and contrast, and record menu opening and dismissal. Compare native motion with Apple Notes [view choices](https://mobbin.com/flows/818e7fc8-d1ce-4a4d-a255-5c5e6639b825?tab=screens) and [recent notes](https://mobbin.com/flows/202f37ab-e3b4-4351-955f-e6a1f4bce6b8?tab=screens).

## Out of scope

Manual editing, caret placement, keyboard input, execution, test output, permanent sidebars and first-version symbol interactions. A worked trace can illustrate values without executing code.

## Interview checkpoint

The initial rounds settled capture analysis and RCA forks. The subsequent landscape reviews consolidated the problem statement, approach comparisons and follow-ups into Explanation. This replaces the earlier separate brief, waiting queue, edge glow and undo menu. The underlying decisions about reading anchors and conversation forks still apply.

## Further notes

The [glossary](../../../GLOSSARY.md) defines the terms. The prototype uses precomputed examples. The minimum readable Fit size for arbitrarily long solutions and the fallback when a view lacks a matching step remain open.
