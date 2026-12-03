---
title: device-lab G2 native — Tamil writing on redroid (Android)
verifies: Touch-driven Tamil handwriting on Android, including real strokes and self-check on the full-size pad.
tier: agent-driven
maxAgeDays: 30
e2e: e2e/tamil-native.lua
---

# device-lab G2 native: Tamil writing on redroid

The native twin of [`device-lab-tamil-writing.md`](device-lab-tamil-writing.md): same steps and gates, same routes,
driven through `wf android` against the installed APK instead of `wf browser` against the web export.
Result: `docs/runbooks/.results/device-lab-tamil-writing-android.json` (`platform: android-redroid`).

## Rules: the human input model

- Act only through input: `wf android draw-strokes-on --id <pad> --source guide|template` (touch strokes read off the screen's pixels, with a hand's timing by default), `tap-on --id`, `swipe`. `get-element`, `assert-visible` and `take-screenshot` only read. Never glyph tables or injected SVG.
- Touch dots on (`wf android run-shell 'settings put system show_touches 1'`), recorded with `wf android start-recording <path>` and `stop-recording`, input log via `WF_ANDROID_INPUT_LOG`.

## Setup

1. APK: `eas build --platform android --profile android-apk-lab`. Take the artifact URL.
2. From `wf vm exec`: pull the current `wf-cli` image for the `wf` binary, boot `redroid/redroid:14.0.0_64only-latest` privileged in agent-shell's dind (`--cpus 1.5`, 720x1280 at 320 dpi), `adb connect` its bridge IP, `wf android adb install -r <apk>`.
The driver script is `.agents/tmp/tamil9.sh` (scratch; its steps are the table below).

## Steps

| # | Do | Expect |
| --- | --- | --- |
| 1 | Open `tamil/handwriting` and tap `TamilCharacter-uyir-a` | The full-size pad shows அ |
| 2 | `wf android draw-strokes-on --id TamilWriteCanvasSurface --source template`, then tap `TamilWriteDone` | Visible ink and “Practice complete” |
| 3 | Open `tamil/alphabet`, tap the first lesson and repeat step 2 | The same pad shows அ and saves its attempt |
| 4 | Tap “Next character” and repeat step 2 for the rest of the lesson | ஆ இ ஈ உ ஊ each reach completion |
| 5 | Open the existing `tamil/uyirmei-k` link and repeat step 2 | The full-size pad opens on க |
| 6 | Repeat step 2 on `tamil/write/word-uyir-a`, `word-uyir-aa` and `word-uyir-i` | Each word shows “Practice complete” |
| 7 | Stop the recording and publish the videos, screenshots and input log | One report links the artifacts |

## Gates

1. Letter and word pads show visible ink and “Practice complete” after actual touch input.
2. The input log holds touch strokes and taps.

## Native differences from the browser run

- The pad is read from `uiautomator` bounds and a `screencap`, not the DOM; guide strokes come from the saturated-green mask (blue ink excluded), thinning, and a trail over the skeleton (`clis/harness-core/src/domain/trace.rs`, `guide_trail`, `cover_tour`).
- Page scrolling is a swipe in the left margin; the canvas has to be on screen for `get-element` and `draw-strokes-on`.
- The leetcode token is not baked into the APK (the artifact URL is public); voice edit and editor typing need another way to hand the app its token.

## Revision 2026-10-12: clean runs

- Warnings are errors: logcat is cleared before and checked after every lesson and word (`wf android clear-logs` before; after, `wf android extended-wait-until --condition '#device:get_logs() == 0' --timeout 0`, which fails with the lines as evidence); any `ReactNativeJS` warning or error line fails the run.
- One recording per letter and per word (`wf android start-recording <path>`, then `stop-recording`), because the screen recorder stops a single file near 3 minutes. Every upload is read back; a missing object fails the run.
- Screen is 480x1040 at 213 dpi (`wf android start-device`, a Galaxy S25 in dp: 360 x 780); the script reads the size with `get-device-state screen` and scales the positions it measured on 540x960.
- Result and evidence: `.results/device-lab-tamil-writing-android.json`.
