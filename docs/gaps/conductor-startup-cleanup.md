---
status: open
area: conductor-serve
paths:
  - "clis/conductor-serve/src/domain/operation.rs"
opened: 2026-12-03
last_verified: 2026-12-03
---
# The desktop mapper rejects three recorded startup cleanup statements

Conductor 0.101.2 issued three lifecycle writes during each workspace-chat capture. Two remove sessions and workspaces associated with a remote hosting server. The third removes local workspaces marked failed or initializing. Stock returned success for all three on both the Lua and agent journeys. Five replies returned `[0, 0]`. The agent journey’s local workspace cleanup returned `[0, 11]`. The mapper classifies all three statements as unsupported lifecycle operations. [Hosted cassettes](https://github.com/nuesslerm/mobile-learning-app/actions/runs/47071846610/artifacts/15711538035) · [Recorded command inventory](../plans/conductor-desktop-rca/workspace-chat-command-inventory.json)

Closing this gap requires an ordinary startup recording from a disposable fixture containing qualifying rows alongside a healthy workspace. Compare the stock and mapped replies, surviving sessions and workspaces, and corresponding RCA threads and worktrees after restart. Neither recording established the cleanup effects on a populated matching fixture.
