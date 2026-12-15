---
status: open
area: wf-bench
paths:
  - "e2e/screen-perf.lua"
  - "clis/wf-bench/src/infrastructure/app_bench/frames.rs"
opened: 2026-12-15
last_verified: 2026-12-15
links: []
---
# The `settings` screen-perf journey fails on the orca, rn and shadcn skins

## What is broken

`wf perf frames --journey settings` on a lab build of the orca, rn or shadcn skin ends with `e2e/screen-perf.lua:108: in main chunk` (orca, rn) or `:95` (shadcn): the cycle route or the ready element of the journey is not found, so no settings reading exists for those skins. The `coding-agent` journey works on all four (app CPU in ms, 3 runs: tamagui 2642, orca 2602, rn 2584, shadcn 4215). Logs: issue #134, D5a item 4.

## Why blocked

Not blocked; not yet looked at beyond the error line.

## What unblocks it

Run the journey on one skin with the Lua report open and find which element id (`spec.ready` or `spec.cycle_ready`) the skin does not render, then give the skins the same test id or key the journey by skin.
