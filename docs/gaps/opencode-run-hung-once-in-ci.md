---
status: open
area: exec-testkit
paths:
  - "libraries/agent-api/exec-testkit/tests/flow_units/testing/model.rs"
  - "libraries/agent-api/exec-testkit/src/testing/opencode.rs"
opened: 2026-12-31
last_verified: 2026-12-31
---
# `opencode run` against the scripted model hung once in CI

## What is broken

In [run 52900928633](https://github.com/nuesslerm/mobile-learning-app/actions/runs/52900928633) (every cache off, so ten crates compiled beside it on 4 cores) `opencode run` 1.19.0 printed `> build · deepseek-v4.1-flash` and nothing more for 120 seconds. It takes 8 to 25 seconds in every other run.

## Why blocked

It could not be reproduced: 51 runs on a 4-core Linux container with 12 busy loops and two opencodes at a time ended in 16 seconds or less. Every outside HTTPS connection left unanswered changes nothing (2 seconds), and with no model behind the port opencode gives up with an error after 64 seconds, so neither is the cause. The failure of that run held neither opencode's log nor the model's requests.

## What unblocks it

The next occurrence: the test now prints opencode's log and the requests the scripted model received. They say whether the request left opencode and whether it was answered.
