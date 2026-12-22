# Landscape code reader

Design record from the seven interview rounds and subsequent prototype reviews. This describes the desired behavior. The [interactive prototype](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape?page-id=26%3A825&node-id=29-15122&starting-point-node-id=29%3A15122&scaling=scale-down) demonstrates selected examples.

## Problem statement

A learner props an iPhone 13 Pro sideways and approaches it from the bottom right with one index finger. They want to see as much of a solution as possible, navigate without losing their place and get another presentation or explanation without leaving the code.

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
9. As a reader using one finger, I want every routine action available through buttons in three presses or fewer.
10. As a returning learner, I want independent state for each implementation and personal defaults for unseen solutions.
11. As a learner, I want AI to interpret a screenshot of a problem and any visible code so I can study the task and compare solutions.
12. As a learner, I want to ask a follow-up through a change in a subsequent screenshot, audio or RCA chat and read the answer alongside the relevant code.
13. As a learner, I want the same generated material available as context in regular RCA chat so I can continue the discussion there.

## Implementation decisions

### Analysis and follow-ups

- Break down the problem statement, including the inputs, expected output and constraints visible in the capture. Offer up to three distinct solutions, from brute force through standard and advanced optimizations where applicable. Explain what each optimization changes and why.
- Provide plain Python 3 and structured pseudocode for each solution. Defer typed Python. Give each solution its own time and space complexity analysis in Big O and explain the contributing operations.
- Show a follow-up in an on-screen pop-up with the question highlighted and the answer in context. Keep the referenced code visible. All generated content must also be presentable as context in regular RCA chat.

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

On a propped-up iPhone, count presses from idle, check reach and contrast, and record menu opening and dismissal. Compare native motion with Apple Notes [view choices](https://mobbin.com/flows/818e7fc8-d1ce-4a4d-a255-5c5e6639b825?tab=screens) and [recent notes](https://mobbin.com/flows/202f37ab-e3b4-4351-955f-e6a1f4bce6b8?tab=screens).

## Out of scope

Editing, caret placement, keyboard input, execution, test output, permanent sidebars and first-version symbol interactions.

## Open interview questions

- What should the first useful result be when the screenshot includes a partial or incorrect attempt?
- How should a changed screenshot distinguish a new problem, more context and a follow-up?
- Which code should an answer refer to if the learner changes views or solutions before it arrives?
- How should incoming answers appear when the brief is already open?
- How should the reader and RCA chat share the discussion, and what should the next prototype demonstrate?

## Further notes

The [glossary](../../../GLOSSARY.md) defines the terms. The prototype uses precomputed examples. The minimum readable Fit size for arbitrarily long solutions and the fallback when a view lacks a matching step remain open.
