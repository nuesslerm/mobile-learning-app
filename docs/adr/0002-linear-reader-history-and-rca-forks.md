# Keep arrows linear and preserve conversation forks in Explanation

A learner who asks a different question from an earlier answer should be able to return to either continuation. Keep one root RCA conversation per problem. Fork at the selected completed turn with its solution version and algorithm steps. Later turns on the original path cannot influence the new answer.

Keep the original path available in both RCA and the reader. Pending, failed or cancelled requests leave history unchanged. On success, share the generated approaches and common follow-ups, then append the new answer on its own path. Preserve the current reading position when it arrives.

## Two ways to select a path

- **History** inside Explanation groups the original discussion and all forks under their problem. Keep Explanation open. The main row selects the original discussion and each indented row selects a fork. Open a new problem at entry 1. Restore the selected path’s last entry, focus and reading positions on return. Use short names derived from the questions so the learner can distinguish two entries numbered 4.
- The **branch icon** appears only on the entry where paths diverge. Its menu lists direct continuations of that entry. A child never inherits its parent’s menu. Keep the 44 pt hit target and give the icon an accessible label such as “Choose continuation from entry 3”.
- **Previous and Next** stay on the selected path, even across a shared entry. Going back and forward retraces the same choice. The [entry number](0003-number-explanations-within-a-problem.md) is local to that path.

Both selectors use the same conversation turns. Switching paths never creates a problem, copies a conversation or sends another request. A shared answer has one read status. Opening a selector alone marks nothing read.

## Trade-off

A flat problem list would repeat the same capture for every alternative. A tree in the main reading view would consume space even when there is no choice to make. Grouping by problem keeps the full history available while the local shortcut costs space only where paths diverge.
