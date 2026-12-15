---
status: open
area: browser-e2e
paths:
  - "e2e/local-run.lua"
opened: 2026-11-21
last_verified: 2026-11-21
links: []
---
# local-run.lua taps Run Local without asserting the mock keyboard is down

## What is broken

A tap on Run Local while the phone frame's mock keyboard is up lands on the key under the button and types a character into the code. The browser helper in `e2e/local-run.lua` can skip dismissal when the helper rail misses its initial wait. The keyboard can still be visible when the next tap runs.

## Why blocked

Not blocked. It has not failed on a hosted run.

## What unblocks it

Make `lower_keyboard` wait on `not device:get_device_state('keyboard').visible` before tapping Run Local.
