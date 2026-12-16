---
paths: frontend/**
name: benchmarking
description: Use when measuring whether a change (compiler on/off, a refactor, a component, a dependency) makes the app faster or lighter. Covers the isolated A/B procedure, pre-flight checks, which tool to measure with (Buoy, wf perf, xctrace, e2e journeys), the artifacts every run must leave behind, and the traps that produced invalid numbers before.
---

# Benchmarking

Buoy on a Sim Farm simulator is the default measuring rig; sections 1-3 and 5-8 apply to any tool. Section 4 lists the rigs, section 9 the artifacts.

A benchmark that was not validated by hand first is noise. Follow the steps in order.

## 1. Pre-flight (do all of it before any measured run)

1. **Mac load.** `sysctl -n vm.loadavg`. Other sessions run `cargo`, `xcodebuild` and `flow-*` tests; a load above ~10 on 14 cores makes every number meaningless. Gate each run on it (`load1 < 10`) and record load before and after. A run that started above the gate is invalid.
2. **Farm room.** `sim_farm_status`: needs 40 GB free disk and 24 GB free RAM (`RAM_LOW` / `DISK_LOW` otherwise). Do not delete other sessions' files to make room without asking.
3. **One simulator, fresh.** `sim_farm_release` with `reset: "full"`, then `sim_farm_acquire` for **one** sim. Two clones of one app share a Buoy device id (`collision: true`), so actions land on an arbitrary device. Run the variants one after the other on the same sim.
4. **Both variants served and warm.** One Metro per variant on its own port (`TAMAGUI_COMPILER=on|off`, same `EXPO_PUBLIC_SKIN`, `EXPO_PUBLIC_SINGLE_SKIN=1`), `rm -rf frontend/mla-tamagui/node_modules/.cache/tamagui` first, then fetch each bundle URL once so the first measured run is not a cold bundle.
5. **Buoy key.** The app reads `EXPO_PUBLIC_BUOY_KEY` from `frontend/mla-tamagui/.env.local` at Metro start; restart Metro after changing it. Vault names: `BUOY_LICENSE_KEY_NUESSLERM`, `BUOY_LICENSE_KEY_NUESSLERM_MISC` (`wf secret get`); never print them.

## 2. Launch and clear the dialogs

`wf ios open-link --relaunch --device <udid> exp://127.0.0.1:<port>`, then:

- Tap **Open** on the system "Open in Expo Go?" dialog (`wf ios tap-on --text Open --optional`). Farm sims have not approved the `exp` scheme; until you tap it the app never starts and Buoy shows no device.
- Tap **Continue** on Expo Go's developer-menu intro sheet. It covers the screen and eats the first gestures.
- Wait for `list_devices` to show `access: "ready"` and `get_routes` to return the route.

## 3. Prove the workload does the work (the manual run)

Never launch an automated batch before one manual run on a fresh sim shows all of this:

- `wf ios take-screenshot <path> --device <udid>` before and after one gesture: the screen really changed (list rows moved), and no sheet, dialog or keyboard is open.
- Use a screen that **scrolls**. The Library home fits on one screen: swiping it renders nothing (24 renders) and looks like a huge "win". Use `/leetcode/library/collection` (160 rows): navigate with `call_action route-events navigate {"path": "/leetcode/library/collection"}`.
- The measurement returns a plausible count (manual run, compiler on: 199 commits, ~7,000 renders, ~455 ms render time for 12 swipes). If it is near zero, the gesture did nothing.

## 4. Measure (pick the rig that answers the question)

| Question | Rig | Artifact |
| --- | --- | --- |
| Everything at once, live, owned by us (fps, host CPU, memory, commits, renders, function self time)? | `wf perf stream --host-process "Expo Go.app" --functions-from <metro host:port> --site frontend/perf-dashboard/dist` plus the app started with `EXPO_PUBLIC_PERF_STREAM_URL`; dashboard at the stream's address; `/summary.json`, `/export.json` | JSONL log + summary JSON |
| How much React work (commits, renders, wasted renders)? | Buoy `highlight-updates` begin/endMeasurement, or `measure_renders` | JSON from `endMeasurement` |
| JS/UI fps, jank, heap over a gesture? | Buoy `perf-monitor` recording (Bench tab: Copy summary / Export JSON) | recording JSON |
| CPU ms, frame cadence, memory growth per journey? | `wf perf frames --json` | `metrics` JSON per run |
| Native CPU/allocations/hangs? | Instruments via `xcrun xctrace record` on the sim (Time Profiler, Allocations) through `wf`, not raw `simctl` | `.trace` |
| Bundle size / compile output? | `wf ci compiler-output`, Metro `--dump-assetmap`, bundle byte size | JSON or text report |
| Startup or a user flow end to end? | Lua/e2e journey with timestamps (`wf ios test`), screen recording | report + MP4 |

Buoy detail:

Per run, same gestures every time (6 swipes down, 6 up, `--duration 500`, `50%,80%` to `50%,25%`):

1. `call_action highlight-updates beginMeasurement`
2. the 12 `wf ios swipe` calls
3. `call_action highlight-updates endMeasurement`: total commits, total renders, `totalRenderMs`, wasted renders, per-component table. This comes back inline.
4. For CPU, frame cadence and memory growth: `wf perf frames --platform ios --device <udid> --url exp://127.0.0.1:<port>/--/ --journey <name> --runs 3 --json` (`cpuMs`, `capturedFrames`, `captureGapP95Ms`, `loopGrowthBytes`; the journey has its own ready-waits).

`call_action` and `wf buoy call` both work; `wf buoy call` starts its own MCP and needs no session, so a script can drive the whole loop.

## 5. A/B order and sample size

- Alternate the variants: on, off, off, on, on, off, … (cancels drift in load and thermals). Never all of one variant first.
- At least 5 runs per variant, report **median and spread** (`(max-min)/median`). A difference smaller than the spread is not a result.
- Relaunch the app before every run (JS state fresh), same sim, same route.
- Keep the rows (variant, load before/after, commits, renders, render ms, cpuMs, frames, memory) in one JSONL under `.agents/tmp/`.

## 6. What to trust

| Metric | Trust | Why |
| --- | --- | --- |
| `highlight-updates` renders / commits / `totalRenderMs` | yes, same gestures | counts React work, load barely moves it |
| `wf perf frames` `cpuMs`, frames, `loopGrowthBytes` | yes, with the load gate | wall-clock-sensitive, so reject loaded runs |
| `wf perf stream` host CPU / memory | yes | CPU is CPU-time delta over wall time of the sim's app process (not `ps %cpu`, a decayed average); memory is RSS. UI fps stays 0 without the native toolkit |
| `wf perf stream` function self time | yes | Hermes sampling over Metro's inspector (Origin header required), idle `[root]` excluded: it names `regExpPrototypeExec`, GC and real functions, unlike JS Top |
| perf-monitor CPU % | no | reads 0 on a dev client without `react-native-performance-toolkit` (JS fallback) |
| JS Top | totals only | `@buoy-gg/js-top` attributes ~99% to "unattributed" on the New Architecture (React and touch work cannot be wrapped from JS); use it only for busy % |
| Buoy Desktop Bench tab | cross-check only | recordings (`perf-monitor startRecording/stopRecording/savePending`) are readable only in the Desktop UI; MCP cannot list their ids |

## 7. Traps that already cost hours

- Starting a run while the Mac was at load 48-365: the numbers are void, not "noisy".
- Two apps on two farm sims: Buoy id collision, calls hit the wrong app.
- `list_devices` empty right after launch: the "Open in Expo Go?" dialog is still up.
- A recording that never scrolled looks 100x cheaper. Check render counts against the manual run.
- Comparing a dev build with the compiler on against a **multi-skin** build confounds the compiler with build shape. Compare the same single-skin dev build, compiler on vs off.
- Do not call a win from one run, or from a comparison of different work.

## 8. Artifacts: what every run leaves behind

A number nobody can re-open is not a result. Each run writes machine-readable output that a later step can diff or act on:

- One JSONL row per run under `.agents/tmp/` (variant, order, load before/after, every metric, `valid`), appended as it finishes so a crash loses nothing.
- The raw tool output next to it (Buoy summary/export JSON, `wf perf frames` JSON, `.trace`), named `<variant>-run<N>`.
- One screenshot of the target screen before the first measured run, and a screen recording for any run you cite as evidence (`wf test publish` for recordable runs).
- A summary script (median, spread, valid-run count per variant) that reads the JSONL, so the verdict is reproducible; log the numbers and the decision in `docs/audits/2026-09-02-token-diet-decision-log.md`.
- Act on it: a compare step (`compare_reports`, or the summary script) decides keep / revert / investigate; never decide from the chat transcript.

## 9. Report

State: which routes and gestures, number of runs per variant, median ± spread for each metric, the load range, what was excluded and why, and which test type ran (this is a runbook/perf measurement, not a unit or flow test).
