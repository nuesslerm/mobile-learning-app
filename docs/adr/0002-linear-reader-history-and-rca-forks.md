# Keep each problem and its forks in one conversation history

Each problem owns one root RCA conversation. **New problem** starts with an empty capture context. **New question** branches from the selected completed turn, even at the last entry. Inherit the evidence, solution version and algorithm steps through that turn. A later answer on Original cannot influence the fork.

## Process captures as they arrive

Bind work to its capture context before processing begins. Publish the inferred problem, code and explanation independently as each becomes useful. Waiting for a quiet period to combine screenshots delayed the first readable result. Processing concurrently means an older result may finish last. Keep capture order and source identity so a late result cannot overwrite a newer correction or appear on another path.

A pending, failed or cancelled question leaves the existing sequence intact. Publish a conversation fork only with its first successful answer. An optimization fork offers a different solution to the same question and inherits that question’s read status. Preserve Original and each fork in RCA and in the reader, with independent saved positions. Switching paths never resubmits a question. Shared entries retain one read status.

## One place to switch paths

Use History for both browsing problems and choosing continuations. A fork belongs to the entry where the paths diverge. Marking every later answer with a fork implied another choice existed there. Use one tree of problems, questions and nested alternatives. Reveal the selected path and its immediate choices when History opens. Separate lists for the first question and the current one made it unclear which question an alternative answered. The [entry arrows](0006-number-questions-on-each-reader-path.md) keep their meaning throughout. Next stays on the selected path. Changing paths requires a selection in History.

The [reader plan](../plans/landscape-reader/spec.md#choosing-a-continuation) specifies the controls, shared prefix and resume behavior.
