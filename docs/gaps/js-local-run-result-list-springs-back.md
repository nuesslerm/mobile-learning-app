---
status: open
area: leetcode
paths:
  - "e2e/js-local-run.lua"
  - "frontend/mla-tamagui/features/leetcode/ui/console/ConsoleSheet.tsx"
  - "frontend/libraries/tamagui-design-system/src/organisms/sheet.tsx"
opened: 2026-12-31
last_verified: 2026-12-31
links:
  - "https://github.com/nuesslerm/mobile-learning-app/actions/runs/52975861864"
  - "https://github.com/nuesslerm/mobile-learning-app/actions/runs/52976946506"
  - "https://github.com/nuesslerm/mobile-learning-app/releases/download/design-141-2026-12-31/ci-52975861864-js-local-run.mp4"
  - "https://github.com/nuesslerm/mobile-learning-app/releases/download/design-141-2026-12-31/ci-52975861864-js-local-run-list-springs-back.png"
---
# In the browser the console's result list scrolls to the Stdout card and springs back to the top

## What is broken

The browser unit `js-local-run` failed on dev commit `8b540f6f6` (run 52975861864) and passed on the next commit (run 52976946506), which changed nothing the unit reads: a pass after a fail. The failing step is `scroll_until_visible{element={id='ConsoleResultStdout'}, from={id='ConsoleBody'}}` in "a printed line shows in the card": 20 swipes in 15 s, and the card was "present, not visible: 1 match off screen".

The recording shows why. Every swipe does scroll the result list: the Stdout card with `hello from js…` is fully on screen. Then the list returns to its top, on its own, before the next swipe. The harness looks after a swipe ends, so the step passes only when its look lands before the list has gone back: in the green run the one look after the first swipe did (579 ms for the whole step).

So the unit is not what is wrong. A reader of the browser app cannot keep the result list scrolled either: the list is the bottom sheet's scroll view (`Sheet.ScrollView`, gorhom's `BottomSheetScrollView`, used through the skin's `SheetScroll`), and in the browser it gives the scroll back after the touch ends.

## Why blocked

Not diagnosed further: which part returns the list (the bottom sheet locking its scrollable while the sheet is below its highest snap point, or the sheet taking the drag and settling) needs the console open in a browser session with touch input. It is the console's, outside the design library work that met it (#141).

## What unblocks it

Open the console on the web export with touch emulation (`wf browser`), swipe the result list of a run that printed, and watch the scroll view's `scrollTop` after the touch ends. Fix the sheet so the list stays where a reader left it, then keep the unit's step as it is: it will pass on every run once the list stays.
