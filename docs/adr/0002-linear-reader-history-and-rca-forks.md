# Keep reader history linear and preserve alternate approaches in RCA

Give each problem one root RCA conversation. When a learner asks from an earlier version, fork the conversation at the corresponding completed turn so later answers cannot influence the new response. The reader keeps undo and redo predictable by showing only the active path, while RCA chat keeps both paths available for review.

## Consequences

Removing later entries from redo after a successful answer leaves the previous conversation intact. Each reader state needs a reference to its conversation and turn so a follow-up can start from the correct context.
