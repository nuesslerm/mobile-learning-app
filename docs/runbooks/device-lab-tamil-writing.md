---
title: device-lab G2 — Tamil letters and words on the tracing canvas
verifies: In the phone-sized web export, the alphabet lessons and Handwriting library open the full-size pad, where tracing keeps the ink and records the learner’s self-check.
tier: agent-driven
packages: frontend/mla-tamagui, frontend/libraries/tamagui-design-system, frontend/libraries/gesture-geometry, clis/wf-harness
maxAgeDays: 30
---

# device-lab G2: Tamil letters and words, marked right

Gate G2 of the device-lab spec ([`spec.md`](../plans/device-lab/spec.md) §7). An agent writes Tamil on the
canvas the way a person does with a finger, and the app offers guidance or a self-check.

An agent runs it step by step through `wf browser`, on a commit that is already on `origin/dev`, and writes the run to `docs/runbooks/.results/device-lab-tamil-writing.json` (`runbook`, `sha`, `ranAt`, `verdict`, `evidence`).
It needs the phase 3 driver work: human touch strokes (I13), `wf browser draw-strokes-on`, the
input log and `wf browser check-taps`.

## Rules: the human input model

- **Act only through input.** Strokes go through `wf browser draw-strokes-on`; taps through `wf browser tap-on`;
  scrolling through `wf browser swipe` or `wf browser scroll-until-visible`. `wf browser get-element` and
  `wf browser hierarchy` read the page; nothing clicks, focuses, sets a value or dispatches an event.
- **Write from what the screen shows.** Trace the faint font template with `wf browser draw-strokes-on --id TamilWriteCanvasSurface --source template`. Enter Guide mode to trace the active guide with `--source guide`.
- **Human strokes.** Every stroke is a touch stroke at hand speed, with tremor (`draw-strokes-on`'s default;
  `--human=false` draws straight and evenly).
- **Look before each decision.** Take a screenshot before each letter, after each stroke and after each check.

## Setup

```bash
wf test prepare --web
# Serve under the export's baseUrl (/mla-tamagui). Served at the root, a dynamic route such as
# /tamil/uyir-1 renders "No lesson with id [lessonId]" (dry run, 2026-10-05).
mkdir -p .agents/tmp/device-lab-serve && ln -sfn "$PWD/frontend/mla-tamagui/dist" .agents/tmp/device-lab-serve/mla-tamagui
setsid nohup node frontend/mla-tamagui/e2e/lib/staticServer.mjs .agents/tmp/device-lab-serve 8800 \
  > .agents/tmp/device-lab-serve.log 2>&1 & echo $! > .agents/tmp/device-lab-serve.pid
mkdir -p .agents/tmp/device-lab-g2
wf browser start-device --device tamil --screen-size iphone-15-pro
wf browser start-recording .agents/tmp/device-lab-g2/g2.mp4
```

## Steps

### A. Alphabet lessons and existing links

| # | Do | Expect |
| --- | --- | --- |
| 1 | Open `/mla-tamagui/tamil/alphabet`, tap the first `TamilLessonRow`, then take a screenshot | The full-size pad shows அ in `TamilWriteCanvasGuideGlyph` |
| 2 | Trace with `wf browser draw-strokes-on --id TamilWriteCanvasSurface --source template`, then tap `TamilWriteDone` | Ink is visible and `TamilWriteVerdict` says “Practice complete” |
| 3 | Tap “Next character” and repeat step 2 for ஆ இ ஈ உ ஊ | Each pad shows the selected letter and saves its attempt |
| 4 | Open the existing `/mla-tamagui/tamil/uyirmei-k` link and repeat step 2 | The full-size pad opens on க and saves the attempt |

### B. Handwriting library

| # | Do | Expect |
| --- | --- | --- |
| 5 | Open `/mla-tamagui/tamil/handwriting` and tap `TamilCharacter-uyir-a` | The full-size pad shows the faint அ template |
| 6 | Repeat step 2 | “Practice complete” and the ink stays visible |

### C. Words

| # | Do | Expect |
| --- | --- | --- |
| 7 | Repeat step 2 at `/mla-tamagui/tamil/write/word-uyir-a` | அம்மா shows “Practice complete” |
| 8 | Repeat step 2 at `/mla-tamagui/tamil/write/word-uyir-aa` | ஆடு shows “Practice complete” |
| 9 | Repeat step 2 at `/mla-tamagui/tamil/write/word-uyir-i` | இலை shows “Practice complete” |

### D. Recording

| # | Do | Expect |
| --- | --- | --- |
| 10 | `wf browser stop-recording`, then `wf browser stop-device --device tamil`; the `.mp4`, its input log and the screenshots are in `.agents/tmp/device-lab-g2/` | The files are there |
| 11 | `wf browser check-taps .agents/tmp/device-lab-g2/g2.mp4` | A dot at every logged tap |
| 12 | Publish `.agents/tmp/device-lab-g2` (videos, screenshots, input logs) as one page | Its link; put it in the result record and the last step's notes |

## Gates

1. **Alphabet and existing links.** All seven letters show visible ink and “Practice complete” on the full-size pad.
2. **Handwriting library.** Selecting அ opens its pad and records an actual drawing.
3. **Words.** அம்மா, ஆடு and இலை each show "Practice complete" after self-check.
4. **Input only.** The input log holds only touch strokes, taps and swipes; `check-taps` passes.

The gate fails on any miss. Fix the app, the mock or the driver, then run it again; never relax a gate.

## Recording the run

`--record` writes `docs/runbooks/.results/device-lab-tamil-writing.json`. Then tick G2 in
[`progress.md`](../plans/device-lab/progress.md) with the record's sha, each verdict, and the
artifacts link.
