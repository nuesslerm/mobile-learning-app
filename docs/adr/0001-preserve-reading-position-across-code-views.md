# Associate reading state with a solution across code views

A learner may compare two implementations of one problem or follow a single implementation through Python and pseudocode. Keep the saved view, layout and reading anchor with each solution, applying personal defaults only on first open. Map the anchor through the corresponding algorithm step when switching views because a source line number or scroll offset changes meaning as wrapping, comments and pseudocode change.

## Live reading preferences

Apply a reading adjustment to the current solution as soon as the learner selects it. A separate confirmation would leave two possible answers to “which view should I return to?” if the learner switches problems or opens an answer mid-adjustment. Dismissing a menu changes only the visibility of the controls. Personal defaults remain a separate choice for unseen solutions.

## Separate the reading mode from the answer

Focus is a reader choice. The operations to emphasize belong to the selected entry. Storing both on each entry made stepping back between follow-ups unexpectedly expand the code. Carry the mode through Previous, Next, forks, incoming results and reopening Explanation until the learner switches it. The naive baseline temporarily shows every step without changing the saved mode.

Keep the generated Python source intact. Folding imports, shortening comments and focusing code are independent presentation choices. Expanding one must leave the others alone. Otherwise a learner trying to inspect one dependency would also lose their place in the algorithm. Recalculate wrapping, anchors and the minimap from the visible presentation.

## Navigation within a solution

Use the minimap for jumps within the current code. Paging arrows looked like the Previous and Next controls in [Explanation](0006-number-questions-on-each-reader-path.md), even though one pair moved through code and the other selected a different answer. A minimap jump changes the reading position while preserving the answer, its highlighted steps and its read status.

## Keep the visible column still

When [Explanation](0006-number-questions-on-each-reader-path.md) replaces the second column, reuse the first column’s layout. Keep its origin, line height, indentation, wrapping, highlights and column break. Make the second column available below the first by scrolling. On return, restore the same spread if the learner stayed in place. If they moved through the code, restore the spread containing the new anchor.

Restoring the first visible line alone left the rest of the code moving. In Word Ladder II a one-point change in line height accumulated down the screen, and a comment wrapped differently in the two views. A fade made the two renderings overlap. Keeping the same breaks can leave space below a function, but lets the learner look away and find the same line again.

## Consequences

Rebuild the minimap from the selected version and its current presentation after reflow. A change of font, comment density or column count can put the same step in a different region. Restore the step first, then locate it on the new map. A folded excerpt that fits has one viewport covering the entire map. Reusing the full solution’s map would suggest that hidden code can still be reached by scrolling. A map section or column number alone cannot recover the learner’s place.

Different implementations of the same problem need independent identities. Each view must support finding the same logical step even when a single source line expands into a block. Returning to the original implementation restores its place without affecting the alternative.

When a change of view, settings or available width requires new line breaks, reflow around the corresponding algorithm step using the learner’s current preferences. Keep the choice of Focus or Full code across optimizations and follow-ups while restoring each solution’s own anchor. The naive baseline always shows the whole solution without overwriting that choice. Scrolling the explanation must leave the code anchor alone. When the pane closes, map the selected entry’s highlighted steps into the restored columns. A temporary cue for a relocated anchor may fade while the entry’s highlights persist.
