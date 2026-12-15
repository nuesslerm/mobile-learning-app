---
status: open
area: ios-e2e
paths:
  - "e2e/leetcode-native.lua"
opened: 2026-12-15
last_verified: 2026-12-15
links: []
---
# `leetcode-native-case-search` timed out on the hosted macOS simulator while its sibling cases passed

## What is broken

`mobile_build / ios-e2e-tests (1)` fails at "Run learner journeys" when `leetcode-native-case-search` runs into its 240 s budget on the hosted macOS simulator. It is intermittent and the duration is spread wide: hosted dev runs, newest first, in seconds: 241 (error, 11d472277), 180 (pass), 227 (pass), 255 (error, 67e05aa5e), 114, 174, 82, 128, 194, 102, 170 (all pass). The sibling cases of the same project pass in 70 to 125 s on the same runs. None of the failing commits touches the app (11d472277 and 67e05aa5e are CI and docs changes), and the case passed on every commit after the Text codemod (b78eebcdd), so it is not that change; the cause is not known.

## Why blocked

Not blocked. The hosted iOS job is not waited on for verification in this repo.

## What unblocks it

Open the bundle of run 49510595655's failing case (`run-7d598bce8a03b64f` on the runner, uploaded with the job's run bundles) and find which wait ran out: first-search latency of the app, simulator boot, or the backend it searches. Do not raise the 240 s budget before that: the passes sit at 82 to 227 s, so the budget is already close to the median.
