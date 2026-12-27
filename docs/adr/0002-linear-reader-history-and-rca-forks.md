# Make path choices explicit in Explanation

A learner who asks a different question from an earlier answer should be able to return to either continuation. Keep one root RCA conversation per problem. Fork at the selected completed turn with its solution version and algorithm steps. Later turns on the original path cannot influence the new answer.

Keep the original path available in both RCA and the reader. Pending, failed or cancelled requests leave history unchanged. On success, share the generated approaches and common follow-ups, then append the new answer on its own path. Preserve the current reading position when it arrives.

## Two ways to select a path

- **History** inside Explanation groups the original discussion and all forks under their problem. Keep Explanation open. The main row selects the original discussion and each indented row selects a fork. Open a new problem at entry 1. Restore the selected path’s last entry, focus and reading positions on return. Label the root Original. Assign each fork a stable number within its problem when its first answer succeeds. Keep that number across reordering and later answers. Show the initiating question under each indented fork.
- **Paths** replaces Next at a split. Show only the shared [entry number](0003-number-explanations-within-a-problem.md) before the choice. Showing two possible totals for the same entry makes it look as though an answer disappeared.
- After the split, show Original or Fork 1, Fork 2 and so on above the position and total. Tapping the label opens the same picker. Pair each label with the full first question on that path. Wrap text and allow scrolling so two similar questions remain distinguishable even when only their endings differ. Choosing a path opens its first distinct answer. Keep a 44 pt hit target. Previous can return to the split, where the reader explicitly chooses again.

Both selectors use the same conversation turns. Switching paths never creates a problem, copies a conversation or sends another request. A shared answer has one read status. Opening a selector alone marks nothing read.

## Trade-off

A flat problem list would repeat the same capture for every alternative. A tree in the main reading view would consume space even when there is no choice to make. Grouping by problem keeps the full history available while the local choice reuses the space for Next or the position counter.
