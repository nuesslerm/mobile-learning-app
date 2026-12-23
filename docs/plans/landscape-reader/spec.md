# Landscape code reader

Design record from the seven interview rounds and subsequent prototype reviews. This describes the desired behavior. The [interactive prototype](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=29-15122&starting-point-node-id=29%3A15122&scaling=scale-down) demonstrates selected examples.

## Problem statement

A learner props an iPhone 13 Pro sideways and reaches up from the bottom corners with both index fingers. Their first priority is to understand a solution at a glance. They want to see as much code as possible, navigate without losing their place and get another presentation or explanation without leaving the code.

## Solution

Use the full 844 × 390 pt landscape viewport, respecting the notch and corners. In the chosen [mixed layout D](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=29-13788&starting-point-node-id=29%3A13788&scaling=scale-down), a vertical glass toolbar sits on the right, the minimap floats alongside it and the arrows sit at the bottom right. The reader can hide everything with one tap.

## User stories

1. As a learner, I want new solutions to open in plain Python 3 so I can read without annotation overhead.
2. As a learner, I want Python 3 and structured pseudocode at the same algorithm step so I can compare representations.
3. As a learner, I want a problem statement and a solution brief so I can compare the approaches and their costs.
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
14. As a learner, I want to see exactly which question an explanation answers, identify the relevant code at a glance and quickly undo or redo what changed.

## Implementation decisions

### Analysis and follow-ups

- Preserve a visible implementation as a separate captured solution. Assess it for correctness and potential issues alongside generated alternatives. When only a statement is present, start with the recommended generated solution.
- Ignore duplicate captures. Each meaningful subsequent screenshot produces one waiting answer covering all changes together. Never ask the learner to clarify a capture.
- Work from the available evidence. State assumptions that affect the answer in the explanation. Leave missing constraints unknown and qualify correctness when the capture is incomplete.
- Opening a capture response creates a reversible reader state. Preserve the source screenshot in RCA chat. In the reader, keep the screenshot, detected changes and detailed assumptions behind a secondary action within the expanded answer. Expanding the answer alone keeps these details hidden.
- Treat questions from screenshots, audio and RCA chat identically. Associate each with the problem, solution version and relevant algorithm steps at the time of asking. Opening an answer restores that context. Undo returns to the state the learner was reading before opening it.
- Generate the content once. The reader and regular RCA chat each present it in their own layout, including the problem, code, complexity analysis, questions, answers, changes and traces.
- Break down the problem statement, including the inputs, expected output and constraints visible in the capture. Offer up to three distinct solutions, from brute force through standard and advanced optimizations where applicable. Explain what each optimization changes and why.
- Provide plain Python 3 and structured pseudocode for each solution. Defer typed Python. Give each solution its own time and space complexity analysis in Big O and explain the contributing operations.
- Show the specific question being answered alongside the relevant code. Keep that code readable while the answer is visible. All generated content must also be presentable as context in regular RCA chat.

### Conversation history

Each distinct problem has one root RCA conversation. Asking from an earlier version automatically forks the discussion at its corresponding completed turn. The reader shows the active path only. Both branches remain accessible in RCA chat. See the [history decision](../../adr/0002-linear-reader-history-and-rca-forks.md).

### Reading an answer

- Only opening an answer applies focus. Highlight the relevant lines, dim unrelated code slightly and use temporary explanatory comments. Keep the enclosing function signature, relevant declarations and two surrounding lines visible. Show subtle ellipses for omitted sections. One control expands or collapses all surrounding code together.
- Refocus restores the initial focused presentation in one press. Collapse surrounding code again, recalculate the layout and center the relevant code.
- Recalculate the column layout for focused code to make best use of the available space. Keep the focused lines stationary where possible when toggling surrounding code. Restore the previous layout on leaving focus.
- Keep the right rail compact. A small question bubble at the bottom right expands to reveal the exact question and temporary controls. Press the question text for the explanation. Put Minimize under the same fingertip as the bubble. It restores the full reading height while keeping the current answer and context. Dismiss to return to the preceding state. Provide a history action for earlier questions and versions.
- An explanation leaves the implementation intact. A clarity rewrite preserves behavior. A requested change such as adding a cache can change behavior. Highlight changed lines in the new version and use undo and redo for comparison. Omit a separate comparison interface. Keep Python, pseudocode, comment levels, the brief and time and space analysis consistent with each revised version.
- Keep undo and redo at the left end of the temporary answer controls, within reach from below. Each answer adds a reversible reader state. Restore code, question, comments, highlighting, layout and reading position together. Reach the original by going back through history. The clock remains dedicated to problem history.
- A follow-up uses the currently displayed state. To ask from an earlier version, undo to that version and ask again. Replace later redo entries only when the new answer arrives successfully. Pending, failed or cancelled requests preserve redo. Keep no alternate branches in the reader.

### Receiving answers

- Every answer waits for the learner to open it, even if the relevant code is still visible. Show the incoming question bubble with an unread dot near the bottom right. Arrival alone never changes the displayed code, focus, layout or reading position.
- While the solution brief or a menu is open, signal the update only with a soft glow that travels around the screen edge once and settles into a thin illuminated border. Leave the content, controls and scroll positions untouched. Clear the border when the capsule becomes available after dismissal.
- Queue waiting answers chronologically and show their count in the expanded controls. Browsing the waiting questions leaves the current reader state intact. Pressing the chosen question opens its answer and focuses the code.

### Word Ladder II prototype

Open the [reader walkthrough](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=69-21146&scaling=scale-down&hide-ui=1) and wait for the dotted question bubble. Tap it to reveal “Why wait to remove a word?” and focus the relevant lines. Context and Refocus switch between the full example and the relevant steps. Press the question for an explanation or use the ellipsis to inspect Source details.

Open the two waiting questions in either order. The rewrite extracts the neighbor generator. The trace shows why removing cog after visiting dog loses the path through log. Use undo, redo and History in the capsule to revisit answers. The toolbar clock still opens problem history.

Open the [solution brief walkthrough](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=69-21182&scaling=scale-down&hide-ui=1) to see the edge notification. Close the brief with the lightbulb to reveal the waiting capsule.

The walkthrough uses prepared Python states in the two-column Word Ladder II reader. Its simulated screenshot excerpt, voice transcript and chat question demonstrate the interactions. Live capture, inference and RCA synchronization remain implementation work.

### Reading and navigation

- Put routine actions in the rightmost quarter where practical. The icon strip offers User Settings, Aa, code view, columns, problem history, problem statement and solution brief. Allow reordering in User Settings. The clock opens history. Only Older and Newer switch problems. Keep the content stationary when opening menus. The gear opens the sole separate preferences screen.
- Fade controls to tappable outlines at rest. Tap the code to hide all controls or restore them. Count any wake tap in the three-press budget. Apply selections immediately and keep adjustment menus open for comparison.
- A single column scrolls vertically. Its arrows move roughly 80% of a viewport. Multiple columns advance one column at a time, retaining overlap. Horizontal swipes over code and vertical swipes on the rail are shortcuts. Leave extra travel at the end so text clears the overlays.
- The translucent minimap shows the whole solution and visible region. Allow broad jumps and scrubbing, slightly enlarging it while active. Default to the right beside the controls. Offer left, horizontal bottom and off. No separate reading-progress indicator.
- Restore the first fully visible line through the corresponding step and briefly highlight the relocated block. See the [reading-state decision](../../adr/0001-preserve-reading-position-across-code-views.md).

### Typography and layout

- Start at 11 pt with 1.2× line height and two spaces of visual indentation. Aa changes font size and indentation, including four spaces. Copying preserves the underlying source. Temporary magnification must preserve layout and position.
- Offer Auto and one, two or three columns. Auto favors a complete solution with the fewest wraps. Otherwise maximize visible source lines while penalizing wrapping. Prefer two columns when comparable. Permit up to 1 pt of configurable shrinkage unless the user fixed the size.
- Break at arguments, operators and collection boundaries. Keep short functions together, avoid stranded declarations and label continued scopes. Widths may vary roughly 20% if that materially reduces wrapping. Hold widths stable during navigation.
- Fit Solution reflows across the available height, hides controls and restores the previous layout on exit. Avoid proportionally shrinking fixed pages into the top half of the screen.
- Offer Short, Long and Hidden comments. Default to Short. Change the actual explanation length and omit hidden comments entirely. Keep step explanations in the code comments.

### Content and preferences

- Structure pseudocode around ALGORITHM or DATA STRUCTURE, named functions, uppercase control flow, explicit END markers, `<-` assignment and `//` comments. Preserve operations and edge cases. Give closing keywords lower emphasis.
- The lightbulb toggles the solution brief. Slide it in from the preferred side, right by default. Divide the screen equally with a flush, square-edged seam. Reflow code into one column. Each half scrolls independently. Dismiss to restore the previous layout and reading anchor.
- User Settings holds personal defaults, themes (Dark, OLED, Light), placement and reading aids. Enable indentation guides, subtle scope shading, paired bracket colors, semantic colors, sticky scope labels, smart breaks and compact blank lines by default. Line numbers start off. Reclaim their gutter and recompute Auto when disabled.
- Use neutral adaptive glass. The menu takes over the trigger area and collapses back on dismissal. Evaluate native Expo UI menus on iOS 26 against the [Apple toolbar demonstration](https://developer.apple.com/videos/play/wwdc2025/323/?time=447). An exact transition from a custom vertical rail still needs device verification.

## Testing decisions

Test the visible reader and its saved state. Use the existing editor preference and native header flows as precedents. Keep EarliestFullConnection and MaxElementUnionFind. Use Word Ladder II and LRU Cache for longer examples.

| Given | When | Then |
| --- | --- | --- |
| A reader at path halving in Find | Switch to pseudocode and change indentation | The same step remains visible and the source is unchanged |
| A saved solution and an unseen implementation of the same problem | Open the alternative, then return | The alternative starts at personal defaults and a closed brief. The original restores its own state |
| A short function followed by another | Select one column | The next function follows immediately and vertical scrolling reaches the end |
| Three visible columns | Advance once | Two columns remain in view |
| Long Union-Find expressions | Enter Fit Solution and exit | The available height is used and the previous anchor and layout return |
| A visible right-hand minimap | Select Bottom, then tap code twice | The horizontal map hides and returns with the other controls |
| The last code block | Advance to the end | No text is trapped behind the controls |
| An expanded question | Press Minimize and press again at the same spot | The full-height code view shows only a small question bubble beside the rail. Reopening restores the same question and context |
| An answer about two related lines | Show and then hide surrounding code | Both lines stay in focus and the rest changes together |
| An explanation followed by a cache rewrite | Undo, then redo | The code and complexity explanation return together for each version |
| A learner who undid the cache rewrite | Ask for a different change and receive it | Redo cannot restore the abandoned cache rewrite |
| A learner who undid the cache rewrite | Ask for another change that fails or is cancelled | Redo still restores the cache rewrite |
| Both panes scrolled independently in the solution brief | An answer arrives | Only the screen border changes and neither pane moves |
| An answer waiting behind the brief | Close the brief, then press the capsule | Closing reveals the bubble. Pressing opens the answer and focuses the relevant code |
| The learner is still on the same line | An answer arrives | The bubble appears and the line stays in place without automatic focus |
| Three waiting answers | Browse the questions | The capsule shows three and the code stays unchanged until a question is opened |
| A screenshot with new constraints and a code change | Receive the same capture twice | One waiting answer covers both changes without asking for clarification |
| A cropped screenshot | Open its answer | The explanation qualifies uncertain conclusions. Viewing the screenshot and detailed interpretation takes an additional action |
| A learner asking from an earlier version | The new answer succeeds | RCA retains both paths and the reader follows only the new path |
| A question asked about Python before switching solutions | Open the answer, then undo | The answer refers to the original version and steps. Undo restores the intervening reading position |
| Surrounding code expanded and scrolled away | Press Refocus | The focused layout returns with the relevant code centered and surrounding code collapsed |

On a propped-up iPhone, count presses from idle, check reach and contrast, and record menu opening and dismissal. Compare native motion with Apple Notes [view choices](https://mobbin.com/flows/818e7fc8-d1ce-4a4d-a255-5c5e6639b825?tab=screens) and [recent notes](https://mobbin.com/flows/202f37ab-e3b4-4351-955f-e6a1f4bce6b8?tab=screens).

## Out of scope

Manual editing, caret placement, keyboard input, execution, test output, permanent sidebars and first-version symbol interactions. A worked trace can illustrate values without executing code.

## Interview checkpoint

Round 7 settled screenshot changes, reversible interpretations, secondary capture details and RCA conversation forks. The learner confirmed the scope. The Word Ladder II walkthrough is ready for design review. Understanding code at a glance remains the priority.

## Further notes

The [glossary](../../../GLOSSARY.md) defines the terms. The prototype uses precomputed examples. The minimum readable Fit size for arbitrarily long solutions and the fallback when a view lacks a matching step remain open.
