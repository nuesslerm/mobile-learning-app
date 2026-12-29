# Number explanations within a problem

Use one ordered sequence for the generated approaches and the completed follow-ups on the active path of a problem. A learner can move from a naive approach to an optimization, a question about it and a rewrite with the same Previous and Next actions. Each position identifies an explanation in that sequence, even when two adjacent explanations use identical code.

A learner looking back at a propped-up phone needs to find the answer in the same place every time. Give every entry the same structure. The naive entry establishes the task and its constraints alongside the complete implementation. Each later entry starts with the specific optimization question or follow-up. Follow both with a direct answer, worked example and takeaway. Keep the code focus with the entry so the learner can put the explanation away and still see which operations support the answer.

## Considered options

Separate solution briefs and a queue of waiting answers made learners choose between two histories to revisit the same algorithm step. Numbering only code revisions would lose explanations and worked traces that leave the implementation unchanged.

The prototype initially led with a problem summary and put follow-up questions below the diagram. That repeated context the learner already knew and made them search for the question. Keep the condensed statement at the start of the naive entry and the original capture in RCA. Selecting an approach belongs to Explanation. A second selector in Code view could change the implementation while leaving a different answer selected.

## Consequences

- Keep the available approaches in increasing optimization order. An ordinary follow-up extends its capture path. New question creates a [fork](0002-linear-reader-history-and-rca-forks.md) with the prefix through the selected entry.
- Treat the displayed number as a position. Keep the referenced solution version, algorithm steps and conversation turn separately. An approach can share a turn with another approach, and a position can refer to a different answer after a fork.
- Select the highlighted steps and explanatory comments by entry. A question can change which lines need explanation without creating a new solution version. A reading anchor records where the learner scrolled. It can move independently of the highlighted steps. Minimizing preserves both. When the same entry returns to two columns, keep the [visible column still](0001-preserve-reading-position-across-code-views.md#keep-the-visible-column-still).
- Show the selected position and available total on every entry, including shared ones. At 6/6 a completed follow-up changes the display to 6/7. Only selecting the new answer moves it to 7/7.
- Keep the follow-up capture count separate from the position, total and read status. A trace from audio adds an entry without a screenshot. Three generated approaches from one initial capture contribute three entries and zero follow-up captures. Changing the code view, focus or layout does not create an entry. A [minimap jump](0001-preserve-reading-position-across-code-views.md#navigation-within-a-solution) leaves the entry number and capture count unchanged, even if the destination contains code discussed in a later answer.

The [reader plan](../plans/landscape-reader/spec.md#one-numbered-sequence) gives a six-entry example with a seventh arrival. [Reading anchors](0001-preserve-reading-position-across-code-views.md) and [conversation forks](0002-linear-reader-history-and-rca-forks.md) retain their own identities across navigation.
