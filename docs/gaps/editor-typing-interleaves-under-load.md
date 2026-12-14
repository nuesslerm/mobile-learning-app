---
status: open
area: leetcode-editor
paths:
  - "e2e/editor-typing.lua"
  - "frontend/mla-tamagui/features/leetcode/ui/ProblemEditorScreen.tsx"
opened: 2026-12-14
last_verified: 2026-12-14
links: []
---
# The web editor can take a typed string with the caret moved mid-way

## What is broken

On run 49242947873 (a1c766b31), `run-error-line` failed at `assert_not_visible(EditorHelperRails)` in `lower_keyboard`. The failure screenshot shows the typed `IndexError` as `Inxt|dexError`: the caret jumped while the script typed, and the keyboard stayed up, so the tap that lowers it never took effect. The unit passed on every later head (7a37989e6, cdeb4918f), and the dark-default goldens it compares are not involved.

## Why blocked

Not blocked. Reproduced locally on 2026-12-14: 1 failure in 17 consecutive runs of `wf test run run-error-line --platform browser` (the failing run's artifacts were overwritten by the next run, so its cause is not confirmed to be the same). A further 40 runs, 15 of them with every core busy, all passed (1 failure in 57 in total), so the race is not reproducible on demand; the next occurrence should be captured from the CI artifact (`test-runs-browser-e2e-*`, `wait-timeout-*.png`).

## What unblocks it

Use the editor typing test to reproduce under CPU load. Type into the editor straight after hydration and log the caret position on each `leetcode.editor.*` event; the script should wait for a log line that says the editor is ready before typing.
