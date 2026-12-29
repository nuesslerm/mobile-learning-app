# Number questions on each reader path

Number the initial problem and completed follow-up questions on the selected path. An optimization answers the same question at the same position. Keep the alternatives together in History so a learner who looks away can return to the same answer even as RCA finishes other work.

## Considered options

ADR 0003 placed each generated approach in the sequence. A single screenshot could open at 3/3, and Next could mean either a faster algorithm or another question. Counting only code revisions would lose explanations that reuse existing code. Numbering questions gives the arrows one predictable meaning and lets the reader publish the base answer while optimization is still running.

A screenshot counter also made a poor notification. Duplicate evidence, a spoken question and a second implementation each affect the sources and the answers differently. The badge counts unread follow-up answers. Sources carries the evidence.

## Consequences

- Keep the question, solution version, conversation turn and [reading anchor](0001-preserve-reading-position-across-code-views.md) separately identifiable. An ordinal is meaningful only on its path.
- A [new question](0002-linear-reader-history-and-rca-forks.md) inherits the selected context. An optimization replaces the approach at that question and may have its own subsequent discussion. Neither adds a step to the parent sequence.
- Opening any approach marks the underlying answer read once. A later optimization, a retry, a change of presentation or a return through History cannot make it unread again.
- Preserve the question, direct answer, worked example, takeaway, walkthrough and costs across approaches. The [Word Ladder II example](../plans/landscape-reader/spec.md#word-ladder-ii-prototype) separates the position, unread count and choice of approach.
