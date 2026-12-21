# Associate reading state with a solution across code views

A learner may compare two implementations of one problem or follow a single implementation through Python and pseudocode. Keep the saved view, layout and reading anchor with each solution, applying personal defaults only on first open. Map the anchor through the corresponding algorithm step when switching views because a source line number or scroll offset changes meaning as type annotations, wrapping and pseudocode change.

## Consequences

Different implementations of the same problem need independent identities. Each view must support finding the same logical step even when a single source line expands into a block. Returning to the original implementation restores its place without affecting the alternative.
