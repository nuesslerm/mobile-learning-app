# Associate reading state with a solution across code views

A learner may compare two implementations of one problem or follow a single implementation through Python and pseudocode. Keep the saved view, layout and reading anchor with each solution, applying personal defaults only on first open. Map the anchor through the corresponding algorithm step when switching views because a source line number or scroll offset changes meaning as wrapping, comments and pseudocode change.

## Consequences

Different implementations of the same problem need independent identities. Each view must support finding the same logical step even when a single source line expands into a block. Returning to the original implementation restores its place without affecting the alternative.

Opening [Explanation](0003-number-explanations-within-a-problem.md) changes the space available for code. Reflow it with the learner’s current typography, indentation and comment settings. Keep the choice of Focus or Full code across optimizations and follow-ups while restoring each solution’s own anchor. The naive baseline always shows the whole solution without overwriting that choice. Scrolling the explanation must leave the code anchor alone. When the pane closes, map the selected entry’s highlighted steps into the restored columns. A temporary cue for a relocated anchor may fade while the entry’s highlights persist.
