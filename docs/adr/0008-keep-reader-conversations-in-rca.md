# Keep reader conversations in RCA

The learner can submit captures from a desktop, lock the phone and continue in chat. RCA owns the problem conversation and exposes it through persistent chat threads and a structured reader API. Both surfaces use the same generated answers, so reopening a discussion requires no model call.

The phone can cache material for offline reading. Moving orchestration from the phone to RCA means the service must track unfinished work, handle explicit cancellation and let clients recover missed results.

Each problem has a root chat thread. Each published fork has its own persistent thread, even if nobody opens it. The service stores one structured answer that chat and the reader each render locally. This keeps formatting off the response path and prevents a separately generated chat transcript from drifting from the reader. Both clients must understand the shared format.
