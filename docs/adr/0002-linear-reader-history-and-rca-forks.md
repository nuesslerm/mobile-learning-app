# Make path choices explicit in Explanation

A learner who asks a different question from an earlier answer should be able to return to either continuation. Keep one root RCA conversation per problem. Fork at the selected completed turn with its solution version and algorithm steps. Later turns on the original path cannot influence the new answer.

Keep the original path available in both RCA and the reader. Pending, failed or cancelled requests leave history unchanged. On success, share the generated approaches and common follow-ups, then append the new answer on its own path. Preserve the current reading position when it arrives.

## Two ways to select a path

- **History** inside Explanation groups the original discussion and all forks under their problem. Keep Explanation open. The main row selects the original discussion and each indented row selects a fork. Open a new problem at entry 1. Restore the selected path’s last entry, focus and reading positions on return. Label the root Original. Assign each fork a stable number within its problem when its first answer succeeds. Keep that number across reordering and later answers. Show the initiating question under each indented fork.
- At a split, Next continues the original path in one tap. Group the fork icon with the forward arrow and its destination number so the choice clearly belongs to the next question. Show only the shared [entry number](0003-number-explanations-within-a-problem.md) before the choice. Showing two possible totals for the same entry makes it look as though an answer disappeared.
- After the split, give the active path its own control alongside the position and total. The prototype is testing a branch icon with the fork number. Tapping the control opens the same picker. Pair each label with the full first question on that path. Wrap text and allow scrolling so two similar questions remain distinguishable even when only their endings differ. Choosing a path opens its first distinct answer. Keep a 44 pt hit target. Returning to the split leaves the original continuation as the default. History still resumes each path independently.

Both selectors use the same conversation turns. Switching paths never creates a problem, copies a conversation or sends another request. A shared answer has one read status. Opening a selector alone marks nothing read.

## Trade-off

A flat problem list would repeat the same capture for every alternative. A tree in the main reading view would consume space even when there is no choice to make. Grouping by problem keeps the full history available while the local choice reuses the space for Next or the position counter.
