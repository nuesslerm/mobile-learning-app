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

## Root cause (2026-12-15)

The failing run's bundle (run 49510595655, `report.json`) records the case's own verdict as `pass` in 217.3 s wall: 16.9 s of script, 200 s of device calls. The hosted iOS driver is slow per call (`open_link` 56 s for two calls, `tap_on` 33 s for two, `assert_visible` 7.8 s median), so the case lands between 82 and 227 s and the 240 s header of `e2e/leetcode-native.lua` cut it off when the runner was slow. `rca-native` and `tamil-native` carry 300.

## Fix

`timeout: 300` in the header, like its siblings (this commit). Open until a hosted run with it passes the case; the slow driver calls themselves are the thing to look at if the durations keep growing (82 to 255 s over eleven runs).
