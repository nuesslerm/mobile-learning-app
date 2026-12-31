---
title: device-lab G1 — voice edit, recorded with tap dots
verifies: On the device-lab render (the lab web export at iPhone 15 Pro size, live backends), an agent solves three leetcode problems by spoken edits alone, tapping like a person, and every tap shows as a dot in the recording
tier: agent-driven
packages: frontend/mla-tamagui, frontend/libraries/voice-edit-dsl, backend/remote-chat-agent, clis/wf-harness
maxAgeDays: 30
---

# device-lab G1: voice edit, recorded with tap dots

Gate G1 of the device-lab spec ([`spec.md`](../plans/device-lab/spec.md) §7). It runs the spoken turns of
[`e2e/voice-edit.lua`](../../e2e/voice-edit.lua) (first written as [`voice-edit-iterative-solve.md`](../archive/README.md)) on the device-lab render, the way a person
would run it, and records every problem on video.

The script itself answers the app's three backend calls (voice-transcribe, voice-plan, edit-stats) from network stubs, with the plan answers committed in `frontend/mla-tamagui/features/leetcode/testing/voiceStubs/`, so the browser e2e needs no backend (issue 86, E3; the Android run still uses the live backend). This runbook is the live check that remains: it needs the backends below and is the only run that shows whisper's and the planner's real quality. `--env live=1` points the script at them too, and `--env agent=1` requires it.

An agent runs it step by step through `wf browser`, on a commit that is already on `origin/dev`, and writes the run to `docs/runbooks/.results/device-lab-voice-edit.json` (`runbook`, `sha`, `ranAt`, `verdict`, `evidence`). A commit not yet on `origin/dev` would leave the recorded sha orphaned by a later rebase.
It needs the phase 3 driver work: touch
taps (I13), the input log and `wf browser check-taps`.

## Rules: the human input model

- **Use normal controls.** Use `wf browser` for taps and observations. Supply speech through
  [the fixture service](../reference/wf-cli.md). In a paired lab build the recorder consumes the
  queued clip on Start. Keep transcript review, planning and edit application live.
- **Touch taps with dots.** Every tap is a touch tap that draws its dot.
- **Look before each decision.** Take a screenshot (`wf browser take-screenshot .agents/tmp/device-lab-g1/<step>.png`)
  or read `wf browser hierarchy` before choosing the next step, as a person reads the screen.
- **Voice only.** Nothing is typed into the editor or into the transcript.

## Setup

Start a [working RCA chain](../solutions/architecture/rca-chain.md) with transcription and a
model executor. Use an ask root within the executor's checkout. Set `EXPO_PUBLIC_AGENT_BASE_URL`
to this service. A full exercise also needs a working LeetCode backend for Run Local and Submit.
Keep credentials and the resulting export private.

In a separate terminal, set `WF_FIXTURES_DIR` to a new private directory and run `wf fixtures serve`.
Use the same directory in the test terminal. For a single live turn with a local server on port 8800, run

```bash
export WF_FIXTURES_SESSION=voice
export EXPO_PUBLIC_DEVICE_LAB=1 EXPO_PUBLIC_DEVICE_INPUTS=1 EXPO_PUBLIC_LEETCODE_AI_EDIT=1
wf test prepare --web --force
mkdir -p .agents/tmp/device-lab-serve .agents/tmp/device-lab-g1
ln -sfn "$PWD/frontend/mla-tamagui/dist" .agents/tmp/device-lab-serve/mla-tamagui
setsid nohup node frontend/mla-tamagui/e2e/lib/staticServer.mts .agents/tmp/device-lab-serve 8800 \
  > .agents/tmp/device-lab-serve.log 2>&1 & echo $! > .agents/tmp/device-lab-serve.pid
wf fixtures create
wf browser test e2e/voice-edit.lua --env base=http://127.0.0.1:8800/mla-tamagui \
  --env out="$PWD/.agents/tmp/device-lab-g1" --env problem=two-sum --env chunk=1 --env live=1 \
  --test-output-dir .agents/tmp/device-lab-g1/bundle
wf fixtures end
wf test publish .agents/tmp/device-lab-g1/bundle
```

The Lua journey launches the editor with a single-use invitation and checks pairing before recording.
For a manual run, open the editor with the [private launch parameters](../reference/wf-cli.md).
Keep the invitation out of screenshots and logs. End the session after collecting its report.
Stop the temporary server and use `wf fixtures shutdown` when done with all sessions.
The default browser scenario without `live=1` uses deterministic backend replies and cannot prove transcription.

## One spoken turn

Every row of the source runbook's problem tables is one turn. Every control is tapped by its id; a selector finds it in
the app frame, beside the editor's own frame.

1. **Prepare speech.** Use the supplied WAV or generate a clip with
   `clip=$(wf fixtures speech "<say>" | jq -r .path)`. Run
   `id=$(wf fixtures upload microphone "$clip" | jq -r '.items[0].id')`.
2. **Record.** Tap with `wf browser tap-on --id ProblemEditorVoiceStartButton`. Wait for
   `wf fixtures wait "$id" consumed 15000` and `wf fixtures wait "$id" finished 45000`.
   Then use `wf browser tap-on --id ProblemEditorVoiceToolbar-Send`. Stop on a failed wait.
3. **Read the transcript** in `ProblemEditorVoiceReviewSheet-TranscriptInput` and take a screenshot. A mis-hearing
   that keeps the meaning ("paleontrome" for palindrome) is sent as it is; the planner reads intent. One that
   changes it (a name, a number, an operator) is said again: queue a fresh clip and tap `ProblemEditorVoiceReviewSheet-ReRecord`, which starts a new recording.
4. **Send** with `ProblemEditorVoiceReviewSheet-Send`. The edit applies on its own, or the alternative picker
   opens: read each row's label, summary and invalid reason, and tap the row that does what was said
   (`ProblemEditorAlternativePicker-Row-<n>`), or `ProblemEditorAlternativePicker-Close` when every row is
   invalid (the whole-solution ask).
5. **Put the keyboard away.** The editor takes focus when the page opens and after every applied edit, and the
   keyboard then covers the mic and Run Local. A native build does the same: the editor's WebView sets
   `keyboardDisplayRequiresUserAction={false}`. Bring Done into view
   (`wf browser scroll-until-visible --element-id EditorAction-Done --from-id EditorActionToolbar --direction RIGHT`)
   and `wf browser tap-on --id EditorAction-Done`.
6. **Run Local.** `wf browser tap-on --id ProblemEditorRunLocalButton` and read
   `ProblemEditorRunOutcomeTotals` (or `-RuntimeError`, `-CompileError`) with `wf browser get-element`; take a screenshot.

Timing comes from the app itself: each turn posts an `edit_stats.client_turn` row to the agent, whose log shows
`transcribeWallMs` (the gates' transcribeMs), `postConfirmWaitMs` (planMs: Send on the transcript to the applied
edit or the picker) and `localFastPath` (the rename), and the planner's own `voice_plan.timing` line
(`plannerMs`, `cacheRead`). An in-page waiter that only listens (a passive `touchend` listener and polling) may
time the same spans from the touch, as a cross-check.

## Steps

Each problem gets its own browser, so each has its own video.

| # | Do | Expect |
| --- | --- | --- |
| 1 | `wf browser start-device --device voice --screen-size iphone-15-pro`, `wf browser start-recording .agents/tmp/device-lab-g1/<problem>.mp4`, then open the paired editor as above; screenshot | The problem in the screen frame: status bar, home indicator, the Python stub, the keyboard up |
| 2 | Put the keyboard away (turn step 5) | The mic and Run Local in view |
| 3 | One turn for every row of problem 1 in `e2e/voice-edit.lua` | That turn's expected code; record the turn's transcript, outcome, timings and the Run Local count in the step notes |
| 4 | `wf browser stop-recording`, then `wf browser stop-device --device voice` | Names the `.mp4`; its input log lies beside it in `.agents/tmp/device-lab-g1/` |
| 5 | `wf browser check-taps .agents/tmp/device-lab-g1/<problem>.mp4` | A dot at every logged tap |
| 6 | Steps 1–5 for problem 2 (`/mla-tamagui/leetcode/two-sum`) and problem 3 (`/mla-tamagui/leetcode/container-with-most-water`) | As above |
| 7 | Publish `.agents/tmp/device-lab-g1` (videos, screenshots, input logs) as one page | Its link; put it in the result record and the last step's notes |

If a problem's editor is not on its stub when it opens, reset it first: `wf browser tap-on --id ProblemEditorResetButton`,
then `wf browser tap-on --id ResetCodeDialog-Confirm`.

## Gates

1. **The source runbook's gates 1–8** hold for all three problems: voice only, monotonic progress, buffer
   always parses, one repair at most, whole-solution asks refused, renames local, latency, caching on. A
   rename is checked by its outcome under the name the transcript carries (whisper writes "lo" as "low").
2. **All-pass.** Run Local reports every test passing at the end of each problem (`14 / 14` for
   `valid-palindrome`).
3. **Taps are visible.** `check-taps` passes for every video.
4. **Input only.** The input log holds only taps, swipes and the microphone.

The gate fails on any miss. Fix the app, the mock or the driver, then run it again; never relax a gate.

## Recording the run

Write `docs/runbooks/.results/device-lab-voice-edit.json` by hand from the step notes: `runbook`, `sha` (the
`origin/dev` commit the run used), `ranAt`, `verdict`, a `criteria` map with one entry per gate, `notes`, and
`evidence` (the published page, per-problem Run Local counts, the turn timings). Then tick G1 in
[`progress.md`](../plans/device-lab/progress.md) with the record's sha and the artifacts link.
