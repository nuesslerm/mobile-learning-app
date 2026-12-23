# Associate reading state with a solution across code views

A learner may compare two implementations of one problem or follow a single implementation through Python and pseudocode. Keep the saved view, layout and reading anchor with each solution, applying personal defaults only on first open. Map the anchor through the corresponding algorithm step when switching views because a source line number or scroll offset changes meaning as wrapping, comments and pseudocode change.

## Live reading preferences

Apply a reading adjustment to the current solution as soon as the learner selects it. A separate confirmation would leave two possible answers to “which view should I return to?” if the learner switches problems or opens an answer mid-adjustment. Dismissing a menu changes only the visibility of the controls. Personal defaults remain a separate choice for unseen solutions.

## Navigation within a solution

Use the minimap for jumps within the current code. Paging arrows looked like the Previous and Next controls in [Explanation](0003-number-explanations-within-a-problem.md), even though one pair moved through code and the other selected a different answer. A minimap jump changes the reading position while preserving the answer, its highlighted steps and its read status.

## Consequences

Rebuild the minimap from the selected version and its current presentation after reflow. A change of font, comment density or column count can put the same step in a different region. Restore the step first, then locate it on the new map. A map section or column number alone cannot recover the learner’s place.

Different implementations of the same problem need independent identities. Each view must support finding the same logical step even when a single source line expands into a block. Returning to the original implementation restores its place without affecting the alternative.

Opening [Explanation](0003-number-explanations-within-a-problem.md) changes the space available for code. Reflow it with the learner’s current typography, indentation and comment settings. Keep the choice of Focus or Full code across optimizations and follow-ups while restoring each solution’s own anchor. The naive baseline always shows the whole solution without overwriting that choice. Scrolling the explanation must leave the code anchor alone. When the pane closes, map the selected entry’s highlighted steps into the restored columns. A temporary cue for a relocated anchor may fade while the entry’s highlights persist.
