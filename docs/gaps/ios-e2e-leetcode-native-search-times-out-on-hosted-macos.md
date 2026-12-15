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

Run 49504918252 (67e05aa5e, a change to a CI baseline file only): `mobile_build / ios-e2e-tests (1)` failed at "Run learner journeys" because `leetcode-native-case-search` ended `error`, `timed out after 240s` (255 s), while `case-neetcode` (122 s) and `case-resume` (71 s) of the same project, and every rca-native and tamil-native case, passed. The next unit started right after, so the simulator itself was alive. This is the only observation so far, no earlier run of the unit is recorded (`nx why`: never stored), and nothing in the commit touches the app, so the cause is not known.

## Why blocked

Not blocked; needs a second sample. The hosted iOS job is not waited on for verification in this repo.

## What unblocks it

On the next hosted run that executes `e2e-leetcode-native`, compare the search case's duration with 255 s. If it recurs, open the case's bundle (`bundle: null` here, so rerun with the recording kept) and find which wait ran out; if it passes, root-cause the slow boot or first-search latency from the job's resource log rather than rerunning.
