# Number explanations within a problem

Use one ordered sequence for the generated approaches and the completed follow-ups on the active path of a problem. A learner can move from a naive approach to an optimization, a question about it and a rewrite with the same Previous and Next actions. Each position identifies an explanation in that sequence, even when two adjacent explanations use identical code.

## Considered options

Separate solution briefs and a queue of waiting answers made learners choose between two histories to revisit the same algorithm step. Numbering only code revisions would lose explanations and worked traces that leave the implementation unchanged.

## Consequences

- Keep the available approaches in increasing optimization order. A successful answer from an earlier position can replace a later follow-up branch. It cannot remove a generated approach.
- Treat the displayed number as a position. Keep the referenced solution version, algorithm steps and conversation turn separately. An approach can share a turn with another approach, and a position can refer to a different answer after a fork.
- Keep read status per follow-up. Count only unread answers on the active path. Changing the code view, focus or layout does not create an entry.

The [reader plan](../plans/landscape-reader/spec.md#one-numbered-sequence) gives a six-entry example. [Reading anchors](0001-preserve-reading-position-across-code-views.md) and [conversation forks](0002-linear-reader-history-and-rca-forks.md) retain their own identities across navigation.
