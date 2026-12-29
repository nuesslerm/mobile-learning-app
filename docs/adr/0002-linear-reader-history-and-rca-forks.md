# Keep each problem and its forks in one conversation history

Each problem owns one root RCA conversation. **New problem** starts with an empty capture context. **New question** branches from the selected completed turn, even at the last entry. Inherit the evidence, solution version and algorithm steps through that turn. A later answer on Original cannot influence the fork.

## Process captures as they arrive

Bind work to its capture context before processing begins. Publish the inferred problem, code and explanation independently as each becomes useful. Waiting for a quiet period to combine screenshots delayed the first readable result. Processing concurrently means an older result may finish last. Keep capture order and source identity so a late result cannot overwrite a newer correction or appear on another path.

A pending, failed or cancelled question leaves the existing sequence intact. Publish a fork only with its first successful answer. Preserve Original and each numbered fork in RCA and in the reader, with independent saved positions. Switching paths never resubmits a question. Shared entries retain one read status.

## One place to switch paths

Use History for both browsing problems and choosing continuations. A fork belongs to the entry where the paths diverge. Marking every later answer with a fork implied another choice existed there. At a branch point History opens on its direct continuations. Everywhere else it opens the problem list. The [entry arrows](0003-number-explanations-within-a-problem.md) keep their meaning throughout. Next at the split follows Original.

The [reader plan](../plans/landscape-reader/spec.md#choosing-a-continuation) specifies the controls, shared prefix and resume behavior.
