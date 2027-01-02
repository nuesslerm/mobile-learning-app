# The `wf` CLI

Every `wf` command with its options and real examples, generated from the help texts (`clis/wf*/src/help/*.txt`, the same text `wf <command> --help` prints) at dev `96788b01e`. Examples come from how the repo calls each command (CI workflows, e2e scripts, goals, runbooks); where the repo has none, one is written from the usage line.

## The tree

```
android                      The Android harness: the CI emulator, driven over adb and its on-device UI
  adb                        Runs adb with the device's serial in front (ANDROID_SERIAL, else WF_ANDROID_SERIAL; plai
  hierarchy                  The screen's elements as JSON (Maestro's `maestro hierarchy`), so an agent can write a
  list-devices               The emulator at emulator-5554: whether it finished booting and whether the act
  stack                      Maps a JavaScript stack the app logged to source lines through an EAS Update's source maps (stdin or --file)
  test                       Runs one Lua script against the Android device (adb by --device, ANDROID_SERI
  start-device               Boots the SDK emulator as a local process at serial emulator-5554 and waits fo
  stop-device                Kills the local emulator process.
buoy                         Buoy's device and app tools from the shell: tools, call, devices, doctor
  call                       Call one Buoy tool and print one JSON line
  devices                    The apps Buoy sees
  doctor                     What buoy_doctor reports
  tools                      List the tools the Buoy server offers
browser                      The browser harness: Chromium framed as a phone, driven through the browser daem
  check-taps                 A post-run check that every tap in a recording's input log (default <video>.inpu
  debug-eval                 Evaluates an expression in the paused top frame; a throw fails (exit 1). Browser
  debug-pause                Holds the page at the next statement it runs. While paused the page runs nothing
  debug-resume               Releases the paused page, or cancels a pending pause. Browser only, as set-break
  debug-step                 One step from the pause (default over). Browser only, as set-breakpoint. Result:
  hierarchy                  The screen's elements as JSON (Maestro's `maestro hierarchy`), so an agent can w
  layers                     One element as a tree of drawn layers, so a design tool can redraw it
  list-devices               What a verb can drive, without starting anything: the daemon, its open sessions 
  test                       Runs one Lua script against the browser harness (Chromium framed as the phone pr
  set-breakpoint             Arms a pausing breakpoint on an original source line, resolved through the page'
  start                      Starts the browser daemon for this checkout, or reuses the running one. Frozen f
  start-device               Opens browser session N, framed as the phone preset P (default WF_BROWSER_SCREEN
  status                     The running daemon's URL and sessions, or exit 1 when none runs. Frozen as start
  stop                       Stops the daemon and every session in it, or exits 1 when none runs. Frozen as s
  stop-device                Closes the session (--device, else the only open one), or every session with --a
  tailnet-forward            Forwards one tailnet host:port to a local port through the daemon's tailnet acce
  tunnel                     Publishes the deployed VM services (vm-ops-api, remote-chat-agent, leetcode-back
design                       The design library, drawn on a canvas (Figma today) from the showcase: code is the source
  script                     Packs captured layer trees into the scripts that draw them as component sets
cache                        The build cache: results of targets and compiler output in one shared store
  compiler                   Run a command with Rust compiles served from the shared store
  status                     Bytes stored against the cap; exits 1 above it
  gc                         Delete cache objects: --evict-to <bytes>, --prefix <p>, or --status
  purge                      Start a new empty generation (every kind starts over; the old entries expire by lifecycle)
  event                      Record one restore or save of a CI cache layer
run                          Build, check or test a package, or what a change reaches; what already passed is replayed
check                        Verify a change or the repository
ci                           What a CI run says about itself: `ci comment` posts what failed on the pushed commit
  comment                    Comment on the pushed commit what failed in this CI run, so whoever watches the commit
exec                         The executor of an rca workspace: attaches a directory to the rca service and performs a model's actions there (the separate binary rca-exec)
  serve                      Attach to rca and serve a workspace until the channel closes
fixtures                     Prepare device inputs and manage test sessions
flow                         The flow harness: vitest over the app's *.flow.test.tsx (harness doubles, jsdom)
  goldens                    The flow harness's golden pass, with no device (`wf flow run` calls it after vite
  run                        Runs the flow tests of frontend/<app> (vitest, vitest.flow.config.ts, --configLo
ui chart|crawl|fuzz          The app's screens: read them from the source, walk them on a device, feed them input
  probe                      Read the hierarchy before and after an optional tap
log                          Emit structured log lines to BetterStack (`wf log emit`, also shipped as the sta
  emit                       Emit one structured log line to BetterStack; prints {"sent":...} and always exit
agent-config                 The .agents/ contract rendered into every tool's config
  sync                       Render the .agents/ contract into every tool config
perf                         Render budgets and native frame and memory profiling
  renders                    Run the React render budgets and unmount leak checks
  frames                     Measure native frame timing and memory growth
bench                        App benchmarks and CLI measurements
  agent-proof                Agent proof: an agent gets a fixed four-step task (open <base>/leetcode/two-sum,
  cli                        Measure CLI cold start, wall time and peak RSS per command (python3 rusage, fres
knowledge                    docs/solutions knowledge index (rank, index, stale) and the Gemini Gem context bundle (index --gemini)
  index                      Rebuild the docs/solutions index; with --gemini, build one ARCHITECTURE.md + repomix bundle and upload it over one Drive file for the Gemini Gem
  rank                       Rank docs/solutions learnings relevant to these files
  stale                      List learnings not touched in --days
rca                          Work on the cheap-model ladder: ask, stats, plan, worker, ladder
  ask                        Run one prompt on the cheap-model ladder (rca): an argument, --prompt, --prompt-
  mcp                        Expose RCA turns to an MCP client over stdio
  plan                       Run docs/plans/<slug>/units.jsonl on git-leased worktrees (the git-state worker)
  stats                      The run-log summary of the cheap-model ladder
  ladder                     The cheap-model ladder's administration
    clear-cooldown           Drop a pool from the cooldown list so the ladder tries it again
  api                        A script is plain Lua 5.4 with these globals
secret                       Manage secrets (macOS Keychain locally; Bitwarden in production — pick with --ba
  cache                      Remove the local copy of the vault
  create                     Create a vault secret, using its registry description as the note
  delete                     Remove secret — macOS backend only
  doctor                     Compare the registry against the vault in BOTH directions and exit non-zero on d
  env                        Print KEY=value lines for all available secrets (eval-safe)
  get                        Print raw value (exits 1 if missing)
  list                       Show all registered secrets and their sources
  login                      Every sign-in a person does from their phone: a tool's, or a web page in any browser here
    show                     Hand a browser that runs on this machine to a person, by a link for their phone
    capture                  Run an ARBITRARY interactive login on the shared VNC desktop from a JSON spec: o
    done                     Signal that an interactive login is finished
    launch-url               Navigate the shared VNC desktop's browser to <url> (e.g. a magic-link URL copied
    list                     List login tools, their mode (link, vnc or local) and any vault key.
    listener                 Run the auth-session listener (inside the shared desktop container): mints the t
  move                       Move a vault secret to another project in place, keeping its key, value, note an
  push-notes                 Sync each secret's registry description into its Bitwarden note (one-way: regist
  registry                   Secrets registry maintenance
    sync                     Rebuild wf after editing registry.json (the registry is compiled into it), then 
  rename                     Rename a vault secret in place, preserving its id (so UUID-addressed consumers k
  rotate-login               Write the login a CI run refreshed back to the vault (codex, codex-ci)
  set                        Store secret (reads from stdin if value omitted) — macOS backend only
  sync-env                   Resolve keys (or --for <app>) through the active backend and write a .env — the 
  update                     Replace an EXISTING vault secret's value in place, keeping its key, note, projec
ship                         Build and push images, promote a tag, publish an EAS Update; nothing here deploys
  eas                        Publish the app to Expo as an EAS Update (frontend/mla-tamagui's publish:eas script)
t3                           The T3-compatible server (T3 Code protocol 2) and its pairing codes (the separate binary t3-serve)
  serve                      Run the server until it is stopped (default 127.0.0.1:3774)
  pair                       Mint a one-time pairing code and print its pairing URL as JSON
test                         The e2e tests: scripted Lua tests in e2e/<name>.lua, each run through its harnes
vm                           The VM's neighbours: BetterStack logs and the tailnet
  logs                       Recent BetterStack log lines (default: last 10m of the backend source), optional
  net                        Tailnet device + auth-key management
    auth-key                 Rotate TS_VM_AUTH_KEY before Tailscale’s 90-day cap expires it
      status                 Report how long TS_VM_AUTH_KEY has left; exits non-zero when rotation is due (re
    device                   Tailnet device records
      list                   Show every tailnet device with its staleness verdict, flagging collision-suffixe
      retire                 Delete stale device records so the next node can claim the bare hostname vm-gate
    resolve                  The name each tailnet host answers to now: the base name, else the first of <nam
    up                       Join this machine to the tailnet (starts tailscaled if stopped)
```

## Gone, and what replaces them

| Was | Now |
|---|---|
| `wf test device` | wf test run |
| `wf test metrics` | wf test publish (it posts the row) |
| `wf test record` | nothing: bundles are the record |
| `wf test enqueue / queue verbs` | the e2e-tests job in CI, or wf test run |
| `wf ci plan tests --latest` | `wf test results --query "<terms>"` |
| the top-level `ask`, `plan` and `worker` | wf rca ask, wf rca plan, wf rca worker |
| the old `worker visual` | wf check --visual |
| the `repo` group's `bench` verbs | wf bench ... |
| the `repo` group's `knowledge` verbs | wf knowledge ... |
| the `repo` group's `sync [--check]`, and the top-level `mcp-guard` | wf agent-config sync [--check], wf agent-config mcp-guard |
| the `repo` group's `ladder` verbs | wf rca ladder ... |
| the `repo` group's `bundle [--check]` | pnpm --filter mla-tamagui run build:editor-bundle (check:editor-bundle) |
| `wf run <script.lua>` | wf android test <lua> / wf browser test <lua>; `wf run <package>` now builds, checks and tests a package |
| android run, browser run (renamed; each an unknown verb since H8) | wf android test <lua>, wf browser test <lua> (`--env`, `--test-output-dir`, `--logpoint` on the browser only; `--goldens` is gone) |
| browser tap, type, press, navigate, trace, screenshot, snapshot, audio-inject, video-check, open, close, list, debug-set (renamed; each an unknown verb since H8) | wf browser tap-on, input-text, press-key, open-link, draw-strokes-on, take-screenshot (or assert-screenshot), hierarchy, wf fixtures upload microphone, check-taps, start-device, stop-device, list-devices, set-breakpoint |
| browser goldens (renamed; an unknown verb since H8) | wf flow goldens |
| android tap, type, press, open, trace, screenshot, keyboard, edit-text, warnings, record start/stop, adb shell, up, down, features (renamed; each an unknown verb since H8, and adb shell is raw adb again) | wf android tap-on, input-text, press-key (or back), open-link, draw-strokes-on, take-screenshot, get-device-state keyboard, get-element --id CodeEditorInput, get-logs (and clear-logs), start-recording/stop-recording, run-shell, start-device, stop-device, list-devices |
| android text, find, wait, stroke, launch, install, help, start, stop, status (dropped; each exits 2 saying why) | input-text, get-element and hierarchy, extended-wait-until, draw-strokes-on, open-link, adb install -r, --help, start-device, stop-device, list-devices |
| `--serial`, `--identifier` (android); `lease --device`; `WF_ANDROID_DEVICE`; `start-device --print` (renamed; each an unknown option since H8, and WF_ANDROID_DEVICE is ignored) | `--device`; `lease --name`; `WF_ANDROID_NAME`; `--dry-run` |
| `--name` (browser); `WF_BROWSER_DEVICE` (renamed; `--name` an unknown option since H8, and WF_BROWSER_DEVICE is ignored) | `--device`; `WF_BROWSER_SCREEN_SIZE` (or `--screen-size`) |
| browser eval, outer-eval, shell-eval, wait-observe, network-stub, network-stub-hits, debug-hits, debug-clear, network-proxy, cookies, memory, coverage, check-clipping, upload, opened-urls, preflight, camera-inject, clipboard, drag, scroll, permission, set-device, stroke (dropped; each exits 2 saying why) | typed reads (get-element, hierarchy, get-logs), Lua run state (device:add_network_stub, test --logpoint), or the daemon RPC the clients call |

## Global options

| Option | Meaning |
|---|---|
| `-V, --version` | output the version number |
| `--json` | output machine-readable JSON lines |
| `--frontend <name>` | frontend app to target (mla-tamagui) (default: "mla-tamagui") |

## android

### `wf android`

The Android harness: the SDK emulator of CI's android-e2e-tests job, driven over adb and its on-device UI server. A device verb drives the adb serial --device names, else ANDROID_SERIAL or WF_ANDROID_SERIAL, else the only device adb lists. Every verb prints one JSON line: {ok, command, platform, device, ms, result} with exit 0; a failure {ok:false, ..., error, next} with exit 1; a usage error {ok:false, error, usage} with exit 2. --json is accepted and ignored. `wf android <command> --help` prints one in full.

Usage: `wf android <command> [options]`

Examples:

```sh
wf android start-device --expo-go
wf android list-devices
```

<details><summary>Full help</summary>

```text
Usage: wf android <command> [options]

The Android harness: the SDK emulator of CI's android-e2e-tests job, driven over adb and its on-device UI server. A device
verb drives the adb serial --device names, else ANDROID_SERIAL or WF_ANDROID_SERIAL, else the only device adb lists. Every
verb prints one JSON line: {ok, command, platform, device, ms, result} with exit 0; a failure {ok:false, ..., error, next}
with exit 1; a usage error {ok:false, error, usage} with exit 2. --json is accepted and ignored. `wf android <command>
--help` prints one in full.

Devices:
  start-device [--expo-go] [--dry-run]
                         boots the emulator as a local process and waits for it
  stop-device [--dry-run]
                         kills it
  list-devices           the device: booted, the activity service up
  hierarchy [--device D] the screen's elements as JSON, to write a selector from
  stack <group> [--platform P] [--file F]
                         maps a logged JavaScript stack (stdin or --file) to source lines through an EAS Update's source maps
  adb [adb-args...]      raw adb with the serial in front (output not wrapped)

Tests:
  test <script.lua>      runs one Lua test (`wf android test --help`); `test --api` prints the script API

A dropped verb (text, find, wait, stroke, launch, install, help, start, stop, status) exits 2 with {error:"dropped",
why, use}; any other unknown verb exits 2 with {error:"unknown verb '<verb>'", verbs, usage}.
```

</details>

### `wf android adb`

Runs adb with the device's serial in front (ANDROID_SERIAL, else WF_ANDROID_SERIAL; plain adb when neither is set). Everything after `adb` goes to adb verbatim, and adb's own output and exit code come back unwrapped. `wf android run-shell` runs a shell command and answers in the envelope.

Usage: `wf android adb [adb-args...]`

Examples:

```sh
wf android adb devices
wf android adb install -r app.apk
```

<details><summary>Full help</summary>

```text
Usage: wf android adb [adb-args...]

Runs adb with the device's serial in front (ANDROID_SERIAL, else WF_ANDROID_SERIAL; plain adb when neither is set).
Everything after `adb` goes to adb verbatim, and adb's own output and exit code come back unwrapped. `wf android run-shell` runs a shell command and answers
in the envelope.

Options:
  -h, --help  display help for command
```

</details>

### `wf android hierarchy`

The screen's elements as JSON (Maestro's `maestro hierarchy`), so an agent can write a selector: every on-screen node with a resource id, an accessibility label, its own text or an EditText's value, in tree order, at most 500. Bounds are the on-screen part. Read from the on-device UI server, or a uiautomator dump with WF_ANDROID_UIA=dump. Every failed wait writes the same dump as evidence. --device is the adb serial (default ANDROID_SERIAL, WF_ANDROID_SERIAL, else the only device).

Usage: `wf android hierarchy [--device D]`

Examples:

```sh
wf android hierarchy --device 127.0.0.1:5555
```

<details><summary>Full help</summary>

```text
Usage: wf android hierarchy [--device D]

The screen's elements as JSON (Maestro's `maestro hierarchy`), so an agent can write a selector: every on-screen node
with a resource id, an accessibility label, its own text or an EditText's value, in tree order, at most 500. Bounds are
the on-screen part. Read from the on-device UI server, or a uiautomator dump with WF_ANDROID_UIA=dump. Every failed wait
writes the same dump as evidence. --device is the adb serial (default ANDROID_SERIAL, WF_ANDROID_SERIAL, else the only
device).

Result: {platform, elements: [{id, label, text, class, bounds: {left, top, right, bottom}, frame}]}
```

</details>

### `wf android list-devices`

The emulator at emulator-5554: whether it finished booting and whether the activity service answers. An empty list when no emulator runs.

Usage: `wf android list-devices`

Examples:

```sh
wf android list-devices
```

<details><summary>Full help</summary>

```text
Usage: wf android list-devices

The emulator at emulator-5554: whether it finished booting and whether the activity service answers. An empty list when
no emulator runs.

Result: {devices: [{name, provider, serial, boot: {completed, activityService}}]}
```

</details>

### `wf android test`

Runs one Lua script against the Android device (Maestro's `maestro test`; adb by --device, ANDROID_SERIAL or WF_ANDROID_SERIAL). The run starts from the Expo Go already running (appStart "reused"); --cold-start force-stops it first, so the script's first deep link loads the app from scratch (appStart "cold"; `wf test run` does this once per job, after a failed unit and when the target changes: another update group). The report's timing carries appStart and startupS. The script drives `device` with the command table's methods (`wf android test --api`); --env K=V fills its `env` table. assert_screenshot compares with its golden (docs/runbooks/goldens/android/, or --goldens-dir) on every run; --update-goldens writes them instead. The test renews its device lease every 60 s while it runs.

Every run ends with <test-output-dir>/report.{json,html} (default .agents/tmp/runs/<script>-<ms>; schema in `wf android test --api`), timing.jsonl and the recording; --publish uploads the run as a bundle (`wf test publish`) and posts its test_runs row. Output: the script's log lines and its report:, bundle:, recording: and goldens: lines.

Usage: `wf android test <script.lua> [--env K=V]... [--publish] [--test-output-dir D] [--no-record] [--update-goldens] [--goldens-dir D] [--device D] [--cold-start]`

Examples:

```sh
wf android test --api
wf android test e2e/editor-typing.lua --env base=exp://u.expo.dev/<projectId>/group/<group>/-- --publish
```

<details><summary>Full help</summary>

```text
Usage: wf android test <script.lua> [--env K=V]... [--publish] [--test-output-dir D] [--no-record] [--update-goldens]
                       [--goldens-dir D] [--device D] [--cold-start] [--speed N]
       wf android test --api [--json]

Runs one Lua script against the Android device (Maestro's `maestro test`; adb by --device, ANDROID_SERIAL
or WF_ANDROID_SERIAL). The run starts from the Expo Go already running (appStart "reused"); --cold-start force-stops
it first, so the script's first deep link loads the app from scratch (appStart "cold"; `wf test run` does this once
per job, after a failed unit and when the target changes: another update group). The report's timing carries appStart and startupS. The script
drives `device` with the command table's methods (`wf android test --api`); --env K=V fills its `env` table.
assert_screenshot compares with its golden
(docs/runbooks/goldens/android/, or --goldens-dir) on every run; --update-goldens writes them instead. --speed N (else WF_TEST_SPEED; 1 to 4, default 1, anything else is a
usage error) runs the user's gestures at N times their pace: the swipe verb's default 400 ms and scroll_until_visible's
600 ms drags are divided by N, never below 250 ms. A duration the script passes, a stroke, typed text (adb types it
at once), a sleep, a wait and a timeout keep their own time. The report's speed says which ran. CI runs Android at 1:
an Android swipe lifts the finger while it still moves, so a shorter one flings further, and a toolbar key it brings in
can fly past the screen; speed 2 waits for a published editor-typing run at 2 with no toolbar key typed on the keyboard.

Every run ends with <test-output-dir>/report.{json,html} (default .agents/tmp/runs/<script>-<ms>; schema in
`wf android test --api`), timing.jsonl and the recording; --publish uploads the run as a bundle (`wf test publish`)
and posts its test_runs row. Output: the script's log lines and its report:, bundle:, recording: and goldens: lines.

Logs instead of a debugger: the run id (<script>-<ms>) goes into every launch link as ?wfRun=<id>, the app puts it on each
BetterStack line it sends, and after the script the harness reads those lines (waiting up to WF_ANDROID_LOGS_WAIT_S, default
30 s, for ingest) and the report's App logs section lists them, crashes first, their stacks mapped to source lines through
the update group's maps (`wf android stack`). It says when lines may be missing (slow ingest, no ingest pair in the build).

Removed: --goldens (assert_screenshot always compares); --logpoint (an Android run loads the EAS Update, which has no inspector: it is
refused with exit 1, and there is no Android debugger; the browser run has one).

Exit: 0 pass, 1 the script failed or the harness errored (the report says which), 2 a usage error, 124 stopped by SIGTERM (report written).
```

</details>

### `wf android stack`

Maps a JavaScript stack the app logged (an `app.crash` line from BetterStack) to source lines. The stack is read from --file, else stdin. <group> is the EAS Update's group id (in its link, `exp://u.expo.dev/<project>/group/<group>`, and in the run summary); the source map comes from the verification bucket, where `wf ship eas` stores the group's maps and summary.json. Hermes frames (`at name (address at bundle:LINE:COL)`) map to `name (source:LINE:COL)`; a frame the map cannot place stays as logged and carries mapped: false. `wf android test` does the same for every crash and error line of its run.

Usage: `wf android stack <group> [--platform P] [--file F]`

Examples:

```sh
wf android stack 0d3a2f1e-9c64-4a7b-8d52-1f6c7e9ab001 --file crash.txt
```

<details><summary>Full help</summary>

```text
Usage: wf android stack <group> [--platform P] [--file F]

Maps a JavaScript stack the app logged (an `app.crash` line from BetterStack) to source lines. The stack is read from --file,
else stdin. <group> is the EAS Update's group id (in its link, `exp://u.expo.dev/<project>/group/<group>`, and in the run
summary); the source map comes from the verification bucket, where `wf ship eas` stores the group's maps and summary.json.
Hermes frames (`at name (address at bundle:LINE:COL)`) map to `name (source:LINE:COL)`; a frame the map cannot place stays as
logged and carries mapped: false. `wf android test` does the same for every crash and error line of its run.

Options:
  --platform <p>         the platform's map (default android)
  --file <path>          read the stack from a file instead of stdin

Result: {group, platform, map, frames: [{raw, mapped, source, line, column, name}], text}
```

</details>

### `wf android start-device`

Boots the SDK emulator as a local process at serial emulator-5554 (the guest reaches the host at 10.0.2.2) and waits for it to boot. The script's progress goes to stderr; stdout carries the one JSON line.

Usage: `wf android start-device [--expo-go] [--dry-run]`

| Option | Meaning |
|---|---|
| `--expo-go` | install Expo Go 58.0.5 once booted |
| `--dry-run` | print the script in result.script instead of running it |

Examples:

```sh
wf android start-device --expo-go
```

<details><summary>Full help</summary>

```text
Usage: wf android start-device [--expo-go] [--dry-run]

Boots the SDK emulator as a local process at serial emulator-5554 (the guest reaches the host at 10.0.2.2) and waits for it
to boot. The script's progress goes to stderr; stdout carries the one JSON line.

Options:
  --expo-go              install Expo Go 58.0.5 once booted
  --dry-run              print the script in result.script instead of running it

Result: {name, expoGo}; with --dry-run {dryRun: true, script}
```

</details>

### `wf android stop-device`

Kills the local emulator process.

Usage: `wf android stop-device [--dry-run]`

| Option | Meaning |
|---|---|
| `--dry-run` | print the script in result.script instead of running it |

Examples:

```sh
wf android stop-device
```

<details><summary>Full help</summary>

```text
Usage: wf android stop-device [--dry-run]

Kills the local emulator process.

Options:
  --dry-run              print the script in result.script instead of running it

Result: {name, stopped: true}; with --dry-run {dryRun: true, script}
```

</details>

### `wf browser`

The browser harness: Chromium framed as a phone, driven through the browser daemon (`wf browser-daemon`). A session is a device: --device names it, and a verb drives the only open session when none is named (a running test's session only when --device names it). Every verb prints one JSON line: {ok, command, platform, device, ms, result} with exit 0; a failure {ok:false, ..., error, next} with exit 1; a usage error {ok:false, error, usage} with exit 2. --json is accepted and ignored. `wf browser <command> --help` prints one in full.

Usage: `wf browser <command> [options]`

Examples:

```sh
wf browser start-device --device primary --color-scheme dark
wf browser open-link http://127.0.0.1:8800/mla-tamagui/leetcode/two-sum
wf browser tap-on --id ProblemEditorRunLocalButton
```

<details><summary>Full help</summary>

```text
Usage: wf browser <command> [options]

The browser harness: Chromium framed as a phone, driven through the browser daemon (`wf browser-daemon`). A session is a
device: --device names it, and a verb drives the only open session when none is named (a running test's session only
when --device names it). Every verb prints one JSON line: {ok, command, platform, device, ms, result} with exit 0; a
failure {ok:false, ..., error, next} with exit 1; a usage error {ok:false, error, usage} with exit 2. --json is accepted
and ignored. `wf browser <command> --help` prints one in full.

Devices:
  start-device --device N [--screen-size P] [--frame F] [--color-scheme S] [--tailnet] [--plain] [--headless]
                         opens session N (starts the daemon when none runs)
  stop-device [--device N | --all]
                         closes the session, or every session
  list-devices           the daemon, the open sessions (with the pid of a test that owns one) and the screen presets
  hierarchy [--device N] [--interactive] [--diff] inspect elements or changes
  layers --id T [--page] | --member M | --screen [--out F]    one element, or the screen, as a tree of drawn layers

Tests:
  test <script.lua>      runs one Lua test (`wf browser test --help`); `test --api` prints the script API

Checks and the tailnet:
  check-taps <video> [--inputs F]
                         every tap in a recording's input log shows its dot in the video (exit 1 when one does not)
  tailnet-forward --host H --port P [--local-port L]
                         forwards one tailnet host:port to a local port, for a page in the device frame
  tunnel [services...]   publishes the deployed VM services on localhost ports (foreground)

Debugger (browser only: there is no Android debugger):
  set-breakpoint <file:line[:condition]> [--device N]
  debug-pause [--timeout ms] | debug-step [over|into|out] | debug-eval <expr> | debug-resume   [--device N]

The daemon (frozen for @lib/browser-client and the cookie-capture service; human text, or one pino line with --json):
  start [--headless] [--screenshot-dir D] | status | stop

A dropped verb (eval, cookies, network-stub, ...) exits 2 with {error:"dropped", why, use}; any other unknown verb exits
2 with {error:"unknown verb '<verb>'", verbs, usage}.
```

</details>

### `wf browser test`

Runs one Lua script against the browser harness (Maestro's `maestro test`): Chromium framed as the phone preset --screen-size (else WF_BROWSER_SCREEN_SIZE, else iphone-15-pro; `wf browser list-devices` lists them), --frame screen|bezel|document (else WF_BROWSER_FRAME). The script drives `device` with the command table's methods (`wf browser test --api`); --env K=V fills its `env` table. --device names the session the test opens (default run-<pid>), marked with the test's pid, so a verb typed by hand never drives it. --logpoint arms a source-mapped logpoint before the first page loads; its hits land in <test-output-dir>/debug.jsonl. assert_screenshot compares with its golden (docs/runbooks/goldens/browser/, or --goldens-dir) on every run; --update-goldens writes them instead.

Every run ends with <test-output-dir>/report.{json,html} (default .agents/tmp/runs/<script>-<ms>; schema in `wf browser test --api`), timing.jsonl and, unless --no-record, run.mp4; --publish uploads the run as a bundle (`wf test publish`) and posts its test_runs row. Output: the script's log lines and its report:, bundle:, recording: and goldens: lines.

Usage: `wf browser test <script.lua> [--env K=V]... [--publish] [--test-output-dir D] [--no-record] [--update-goldens] [--goldens-dir D] [--logpoint file:line[:cond]]... [--device D] [--screen-size P] [--frame F] [--cdp-endpoint URL]`

Examples:

```sh
wf browser test --api
wf browser test e2e/web-goldens.lua --env base=http://127.0.0.1:8080 --screen-size iphone-15-pro
```

<details><summary>Full help</summary>

```text
Usage: wf browser test <script.lua> [--env K=V]... [--publish] [--test-output-dir D] [--no-record] [--update-goldens]
                       [--goldens-dir D] [--logpoint file:line[:cond]]... [--device D] [--screen-size P] [--frame F]
                       [--speed N] [--cdp-endpoint URL]
       wf browser test --api [--json]

Runs one Lua script against the browser harness (Maestro's `maestro test`): Chromium framed as the phone preset
--screen-size (else WF_BROWSER_SCREEN_SIZE, else iphone-15-pro; `wf browser list-devices` lists them), --frame
screen|bezel|document (else WF_BROWSER_FRAME). The script drives `device` with the command table's methods
(`wf browser test --api`); --env K=V fills its `env` table. --device names the session the test opens (default
run-<pid>), marked with the test's pid, so a verb typed by hand never drives it. --logpoint arms a source-mapped
logpoint before the first page loads; its hits land in <test-output-dir>/debug.jsonl. assert_screenshot compares
with its golden (docs/runbooks/goldens/browser/, or --goldens-dir) on every run; --update-goldens writes them instead.
--speed N (else WF_TEST_SPEED; 1 to 4, default 1, anything else is a usage error) runs the user's gestures and typing
at N times their pace: the swipe verb's default 400 ms, scroll_until_visible's 600 ms drags and the pauses between typed
keys are divided by N, a swipe never below 250 ms so a drag stays a drag. A duration the script passes, a stroke, a
sleep, a wait and a timeout keep their own time. The report's speed says which ran; CI runs the browser at 2.

--cdp-endpoint URL attaches the run to a desktop page at a loopback DevTools endpoint.
The script can read the existing page immediately, and the run detaches on exit.

Every run ends with <test-output-dir>/report.{json,html} (default .agents/tmp/runs/<script>-<ms>; schema in
`wf browser test --api`), timing.jsonl and, unless --no-record, run.mp4; --publish uploads the run as a bundle
(`wf test publish`) and posts its test_runs row. Output: the script's log lines and its report:, bundle:,
recording: and goldens: lines.

Removed: --goldens (assert_screenshot always compares).

Exit: 0 pass, 1 the script failed or the harness errored (the report says which), 2 a usage error, 124 stopped by SIGTERM (report written).
```

</details>

### `wf browser start-device`

Opens browser session N, framed as the phone preset P (default WF_BROWSER_SCREEN_SIZE, else iphone-15-pro; `wf browser list-devices` lists the presets), and starts the daemon when none runs (not under WF_BROWSER_NO_START). --frame screen (default, or WF_BROWSER_FRAME) overlays the status bar and home indicator as iOS does; bezel draws the phone; document gives the chrome its own rows, for a page that is not the app. --tailnet (or WF_BROWSER_TAILNET) routes the page through the tailnet; --plain opens a plain page with no device frame, a little larger than the phone; --frame none one of exactly the phone's size. A preset given to --device exits 2 and names --screen-size. Record with start-recording and stop-recording.

Usage: `wf browser start-device --device N [--screen-size P] [--frame screen|bezel|document|none] [--color-scheme light|dark|system] [--tailnet] [--plain] [--headless] [--no-markers] [--keep-drawings]`

Examples:

```sh
wf browser start-device --device code --screen-size iphone-15-pro
wf browser start-device --device primary --color-scheme dark
```

<details><summary>Full help</summary>

```text
Usage: wf browser start-device --device N [--screen-size P] [--frame screen|bezel|document|none] [--color-scheme light|dark|system] [--tailnet] [--plain] [--headless] [--no-markers] [--keep-drawings]

Opens browser session N, framed as the phone preset P (default WF_BROWSER_SCREEN_SIZE, else iphone-15-pro;
`wf browser list-devices` lists the presets), and starts the daemon when none runs (not under WF_BROWSER_NO_START).
--frame screen (default, or WF_BROWSER_FRAME) overlays the status bar and home indicator as iOS does; bezel draws the
phone; document gives the chrome its own rows, for a page that is not the app. --tailnet (or WF_BROWSER_TAILNET) routes
the page through the tailnet; --plain opens a plain page with no device frame, a little larger than the phone; --frame none
one of exactly the phone's size. A preset given to --device exits 2 and names --screen-size. --no-markers leaves the dots and arrows of taps and swipes off the page, for screenshots of the
app alone. --keep-drawings lets `wf browser layers` read what a WebGL canvas shows. Record with start-recording and stop-recording.

Result: the session's summary {name, engine, renderMode, devicePreset, orientation, keyboardMode, colorScheme, ...}
```

</details>

### `wf browser stop-device`

Closes the session (--device, else the only open one), or every session with --all. The daemon keeps running: `wf browser stop` ends it.

Usage: `wf browser stop-device [--device N | --all]`

Examples:

```sh
wf browser stop-device --device code
wf browser stop-device --all
```

<details><summary>Full help</summary>

```text
Usage: wf browser stop-device [--device N | --all]

Closes the session (--device, else the only open one), or every session with --all. The daemon keeps running:
`wf browser stop` ends it.

Result: {closed: [names]}
```

</details>

### `wf browser list-devices`

What a verb can drive, without starting anything: the daemon, its open sessions (owner is the pid of the test that opened one; a verb drives that session only when --device names it) and the screen presets start-device takes.

Usage: `wf browser list-devices`

Examples:

```sh
wf browser list-devices
```

<details><summary>Full help</summary>

```text
Usage: wf browser list-devices

What a verb can drive, without starting anything: the daemon, its open sessions (owner is the pid of the test that opened
one; a verb drives that session only when --device names it) and the screen presets start-device takes.

Result: {daemon: {running, url}, devices: [{name, renderMode, devicePreset, orientation, colorScheme, owner, ...}],
screens: [{id, label, viewport: {width, height}, dpr, ...}]}
```

</details>

### `wf browser hierarchy`

The screen's elements as JSON (Maestro's `maestro hierarchy`), so an agent can write a selector: every on-screen element with a test id, an accessibility label, its own text or a field value, the app page first, then its same-origin frames (the editor's web view), at most 500. Bounds are clipped to the screen; text is a field's value for an input. Every failed wait writes the same dump as evidence.

Usage: `wf browser hierarchy [--device N] [--interactive] [--diff] [--markup]`

Examples:

```sh
wf browser hierarchy
wf browser hierarchy --device code
wf browser hierarchy --interactive --diff
wf browser hierarchy --markup
```

<details><summary>Full help</summary>

```text
Usage: wf browser hierarchy [--device N] [--interactive] [--diff] [--markup]

The screen's elements as JSON (Maestro's `maestro hierarchy`), so an agent can write a selector: every on-screen element
with a test id, an accessibility label, its own text or a field value, the app page first, then its same-origin frames
(the editor's web view), at most 500. Bounds are clipped to the screen; text is a field's value for an input. Every
failed wait writes the same dump as evidence.

Result: {platform, elements: [{id, label, text, bounds: {left, top, right, bottom}, frame}]}

`--interactive` reads Chrome's accessibility tree for the app. It reports interactive roles and computed names, including
unnamed controls, with a test id when available. Result: {platform, scope, elements: [{id, role, name, frame}]}.

`--diff` compares with the previous diff read for this device and scope. Its first read establishes the baseline. It ignores
bounds changes and reports visible elements or, with `--interactive`, accessibility controls.
Result: {platform, scope, baseline, added, removed, changed: [{before, after}]}.

Use --markup for a bounded HTML fragment on each visible DOM element. The
fragment contains the opening tag and selector attributes. The visible DOM
view with markup omits form field values.
```

</details>

### `wf browser layers`

One element as a tree of drawn layers, so a design tool can redraw it: the element with this test id and everything visible inside it, read from the page's computed styles. --member takes instead the first drawn root of a design system member (its data-ds-root mark), for a screen with no test id of its own, e.g. --member ChatSurface. --page gives the element the screen as its box and adds, after its own layers, what the page draws outside the tree it is in (an open sheet or dialog: each child of the body that does not hold the element). --screen takes everything the page draws, with the screen as its box, and leaves out what is scrolled out of it. Boxes are CSS px relative to the element's own top left corner. An element that paints nothing and holds nothing is left out; at most 2000 layers.

Usage: `wf browser layers --id <test id> [--page] | --member <name> | --screen [--out <file>] [--device N]`

Examples:

```sh
wf browser layers --id ShowcaseSpecimen
wf browser layers --id ShowcaseSpecimen --out .context/tmp/layers/compact-icon-button.default.json --device showcase
wf browser layers --member ChatSurface --out .context/tmp/pilot2/real-tamagui-dark.json --device chat
```

<details><summary>Full help</summary>

```text
Usage: wf browser layers --id <test id> [--page] | --member <name> | --screen [--out <file>] [--device N]

One element as a tree of drawn layers, so a design tool can redraw it: the element with this test id and everything
visible inside it, read from the page's computed styles. --member takes instead the first drawn root of a design
system member (its data-ds-root mark), for a screen with no test id of its own, e.g. --member ChatSurface. --page
gives the element the screen as its box and adds, after its own layers, what the page draws outside the tree it is
in (an open sheet or dialog: each child of the body that does not hold the element).
--screen takes everything the page draws, with the screen as its box, and leaves out what is scrolled out of it. Its
images, canvases, videos and picture backgrounds bring their own pixels, and a wrapped text its line breaks as shown. A
page inside the page (an iframe) brings its own layers, or, where it gives no access, a picture of its place (not in a device frame).
Boxes are CSS px relative to the element's own top left corner.
An element that paints nothing and holds nothing is left out; at most 2000 layers. An inline element with a fill or
a border that a line break cuts is one frame a line, each holding what lies on its line.
An SVG shown whole from a data URI, as an image or a background, is an svg layer named `picture`.

Result: {screen: {width, height, dpr}, origin: {x, y}, backdrop, layers, root}: origin is where the element's top left
corner stood on the screen, in CSS px; backdrop is the opaque colour {hex, alpha} behind the element's top left corner
(the last opaque box there in document order, else the page's own colour), or null. A layer is {type, name, x, y,
width, height} and, where they apply:
  type      frame | text | svg | image | canvas | video | iframe
  id, role  the element's own test id and ARIA role
  label     its accessible label (aria-label), where that is not already its name
  fill      {hex, alpha}: the background colour, or a text's colour
  border    {top, right, bottom, left}: each {width, color} or null
  radius    [top left, top right, bottom right, bottom left]
  opacity, shadow (CSS box-shadow, an outline at the edge as one), backdropFilter (CSS), backgroundImage (CSS), clip (it hides what overflows)
  layout    a flex container's {direction, gap, padding: [top, right, bottom, left], justify, align, wrap}
  absolute, grow, alignSelf   how the element sits in its parent
  held                        the edges an absolute element's style names, top first: "rbl"
  characters, lines, font: {family, size, weight, italic, lineHeight, letterSpacing, tabular}, align, decoration, truncated,
            placeholder, field   a text layer (one per text node, or a field's value or placeholder; `field` marks
            either of those, whose box is the field's own and not the drawn text's, and whose `lines` is the
            lines a text area's box holds, 1 for a one-line field); `tabular` is there, true, on a font set in
            tabular numerals. A field that shows no text (a checkbox, a radio button, a slider) gives none, and a
            password gives a dot for each of its characters. A run that starts part-way along a line and
            wraps is one text layer a line, each with the words and the box of its line. Text keeps its spaces
            and line breaks where the page does (`white-space: pre` and its kin); elsewhere a run of them is
            one space. The spaces that end a text are no part of it or its box, nor are those that start one
            unless the page keeps them. A `truncated` text gives all of its words in the width the page leaves
            them, where an ellipsis ends it
  svg       an svg's markup with its computed paints written as attributes, and a place given as a share of
            the drawing (x1="50%") as the length it comes to. One stretched unevenly to its box,
            or with strokes that keep their width whatever its scale (non-scaling-stroke), is written in the
            box's own px: each shape as the path of where its corners fall, dashes as the lines that show
            An svg with words set upright at their own size is a frame of its drawing and a text layer for each
            of them; turned or scaled words stay in the markup
  src       an image's address
  pixels    with --screen: an image, a canvas, a video or a picture background on its own, without what stands on it, as a PNG in
            base 64 at the screen's pixels; `unread` says instead why the page could not draw it
  brokenAsShown  with --screen: true on a wrapped text whose `characters` break where the page broke its lines
  components  the design system components this layer is the root of, outermost first: each marks its root with a
            `display: contents` wrapper carrying data-ds-root; such a wrapper has no box and is never a layer itself
  children  the layers inside, in document order

--out writes the result to the file as JSON and answers {path, screen, backdrop, layers}. The page script is
TypeScript: Node 22.13 or later (WF_NODE, else node on the PATH) reads it.
```

</details>

### `wf browser check-taps`

A post-run check that every tap in a recording's input log (default <video>.inputs.jsonl, written beside a recording by start-recording or a test run) shows its tap dot in the video within 1500 ms. No daemon is needed.

Usage: `wf browser check-taps <video> [--inputs inputs.jsonl]`

Examples:

```sh
wf browser check-taps .agents/tmp/device-lab-g3/g3.mp4
```

<details><summary>Full help</summary>

```text
Usage: wf browser check-taps <video> [--inputs inputs.jsonl]

A post-run check that every tap in a recording's input log (default <video>.inputs.jsonl, written beside a recording by
start-recording or a test run) shows its tap dot in the video within 1500 ms. No daemon is needed.

Result: {taps, dotsFound, missing: [], pass: true}; a tap with no dot fails (exit 1) with the check as evidence and the
missing tap times in the error.
```

</details>

### `wf browser set-breakpoint`

Arms a pausing breakpoint on an original source line, resolved through the page's source maps (a path suffix is enough; an unknown file fails naming the files that have maps). The condition runs in the page's scope. When it hits, the page holds there: read it with debug-eval, move with debug-step, release it with debug-resume. A logpoint that never pauses is armed by the test (`wf browser test --logpoint file:line[:cond]`). Browser only: there is no Android debugger.

Usage: `wf browser set-breakpoint <file:line[:condition]> [--device N]`

Examples:

```sh
wf browser set-breakpoint src/loop.ts:3
wf browser set-breakpoint lib/logger.ts:95:level === "warn"
```

<details><summary>Full help</summary>

```text
Usage: wf browser set-breakpoint <file:line[:condition]> [--device N]

Arms a pausing breakpoint on an original source line, resolved through the page's source maps (a path suffix is enough;
an unknown file fails naming the files that have maps). The condition runs in the page's scope. When it hits, the page
holds there: read it with debug-eval, move with debug-step, release it with debug-resume. A logpoint that never pauses is
armed by the test (`wf browser test --logpoint file:line[:cond]`). Browser only: there is no Android debugger.

Result: {id, file, line, resolved, scripts}
```

</details>

### `wf browser debug-pause`

Holds the page at the next statement it runs. While paused the page runs nothing, so waits block: resume first. Browser only, as set-breakpoint.

Usage: `wf browser debug-pause [--device N] [--timeout ms]`

Examples:

```sh
wf browser debug-pause --timeout 2000
```

<details><summary>Full help</summary>

```text
Usage: wf browser debug-pause [--device N] [--timeout ms]

Holds the page at the next statement it runs. While paused the page runs nothing, so waits block: resume first. Browser
only, as set-breakpoint.

Result: {paused: true, reason, function, file, line, column, frames: [...], locals: {...}, action}, or, when no
JavaScript ran within the timeout (default 5000): {paused: false, pending: true, waitedMs, hint}
```

</details>

### `wf browser debug-step`

One step from the pause (default over). Browser only, as set-breakpoint.

Usage: `wf browser debug-step [over|into|out] [--device N] [--timeout ms]`

Examples:

```sh
wf browser debug-step over
```

<details><summary>Full help</summary>

```text
Usage: wf browser debug-step [over|into|out] [--device N] [--timeout ms]

One step from the pause (default over). Browser only, as set-breakpoint.

Result: the new location, as debug-pause answers it
```

</details>

### `wf browser debug-eval`

Evaluates an expression in the paused top frame; a throw fails (exit 1). Browser only, as set-breakpoint.

Usage: `wf browser debug-eval <expr> [--device N]`

Examples:

```sh
wf browser debug-eval ticks
```

<details><summary>Full help</summary>

```text
Usage: wf browser debug-eval <expr> [--device N]

Evaluates an expression in the paused top frame; a throw fails (exit 1). Browser only, as set-breakpoint.

Result: {expression, value, type, function, file, line}
```

</details>

### `wf browser debug-resume`

Releases the paused page, or cancels a pending pause. Browser only, as set-breakpoint.

Usage: `wf browser debug-resume [--device N]`

Examples:

```sh
wf browser debug-resume
```

<details><summary>Full help</summary>

```text
Usage: wf browser debug-resume [--device N]

Releases the paused page, or cancels a pending pause. Browser only, as set-breakpoint.

Result: {resumed, paused: false}
```

</details>

### `wf browser set-camera-input`

Loads a test image or video into the current browser page's simulated camera. Open the app page first. Supported formats are PNG, JPEG, WebP, WebM and MP4. Load the source again after a full navigation. `--grant-permission` grants camera access in the selected browser session after the source loads.

Usage: `wf browser set-camera-input <file> [--grant-permission] [--device N]`

Examples:

```sh
wf browser set-camera-input qr.png --grant-permission
```

<details><summary>Full help</summary>

```text
Usage: wf browser set-camera-input <file> [--grant-permission] [--device N]

Loads a test image or video into the current browser page's simulated camera. Open the app page first.
Supported formats are PNG, JPEG, WebP, WebM and MP4. Load the source again after a full navigation.
--grant-permission grants camera access in the selected browser session after the source loads.

Result: {path, width, height, frames}
```

</details>

### `wf browser tailnet-forward`

Forwards one tailnet host:port to a local port through the daemon's tailnet access, so a page in the device frame can reach it; a second forward to the same target reuses the first. The daemon starts when none runs.

Usage: `wf browser tailnet-forward --host H --port P [--local-port L]`

Examples:

```sh
wf browser tailnet-forward --host leetcode-backend-prod --port 8789 --local-port 8789
```

<details><summary>Full help</summary>

```text
Usage: wf browser tailnet-forward --host H --port P [--local-port L]

Forwards one tailnet host:port to a local port through the daemon's tailnet access, so a page in the device frame can
reach it; a second forward to the same target reuses the first. The daemon starts when none runs.

Result: {url, localPort, reused}
```

</details>

### `wf browser tunnel`

Publishes the deployed VM services (vm-ops-api, remote-chat-agent, leetcode-backend, leetcode-capture; all by default) on localhost ports (remote port + 10000) through tailscaled's userspace SOCKS5 listener, then prints the env for a deployed-service suite and stays in the foreground until Ctrl-C (a backgrounded tunnel serves a stale mapping after the VM is recreated). A port already in use is reported as already forwarding.

Usage: `wf browser tunnel [services...]`

Examples:

```sh
wf browser tunnel vm-ops-api
wf browser tunnel remote-chat-agent leetcode-backend
```

<details><summary>Full help</summary>

```text
Usage: wf browser tunnel [services...]

Publishes the deployed VM services (vm-ops-api, remote-chat-agent, leetcode-backend, leetcode-capture; all by default)
on localhost ports (remote port + 10000) through tailscaled's userspace SOCKS5 listener, then prints the env for a
deployed-service suite and stays in the foreground until Ctrl-C (a backgrounded tunnel serves a stale mapping after the
VM is recreated). A port already in use is reported as already forwarding.
```

</details>

### `wf browser start`

Starts the browser daemon for this checkout, or reuses the running one. Frozen for @lib/browser-client and the cookie-capture service: it prints the URL as text, or with --json one pino line {level, time, pid, hostname, result: {url, mode}, msg}.

Usage: `wf browser start [--headless] [--screenshot-dir D]`

Examples:

```sh
wf browser start --headless
```

<details><summary>Full help</summary>

```text
Usage: wf browser start [--headless] [--screenshot-dir D]

Starts the browser daemon for this checkout, or reuses the running one. Frozen for @lib/browser-client and the
cookie-capture service: it prints the URL as text, or with --json one pino line {level, time, pid, hostname,
result: {url, mode}, msg}.
```

</details>

### `wf browser status`

The running daemon's URL and sessions, or exit 1 when none runs. Frozen as start: with --json one pino line carrying result: {url, activeBrowserName, browserCount, browsers}.

Usage: `wf browser status`

Examples:

```sh
wf browser --json status
```

<details><summary>Full help</summary>

```text
Usage: wf browser status

The running daemon's URL and sessions, or exit 1 when none runs. Frozen as start: with --json one pino line carrying
result: {url, activeBrowserName, browserCount, browsers}.
```

</details>

### `wf browser stop`

Stops the daemon and every session in it, or exits 1 when none runs. Frozen as start.

Usage: `wf browser stop`

Examples:

```sh
wf browser stop || echo "no browser daemon was running"
```

<details><summary>Full help</summary>

```text
Usage: wf browser stop

Stops the daemon and every session in it, or exits 1 when none runs. Frozen as start.
```

</details>

## cache

### `wf design`

The design library, drawn on a canvas (Figma today) from the showcase: code is the source. Only `publish` and `unpublished` reach the canvas; every other command writes a script for an agent to run there, or reads a file.

Usage: `wf design <command>`

Examples:

```sh
wf design script --layers .context/tmp/layers/tamagui-dark --skin tamagui --out .context/tmp/figma/scripts
```

<details><summary>Full help</summary>

```text
Usage: wf design <command>

The design library, drawn on a canvas (Figma today) from the showcase: code is the source. Only `publish` and
`unpublished` reach the canvas; every other command writes a script for an agent to run there, or reads a file.

Commands:
  capture --export <dir> --skin <id> --out <dir>
                         captures every declared showcase state of one skin: its layers and a screen shot
  script --layers <dir> [--light <dir> [--bind]] --skin <id> --out <dir>
                         packs captured layer trees into the scripts that draw them as component sets, their
                         paints bound to Light and Dark colours when both appearances were captured
  structure --layers <dir> --out <file> [--check]
                         writes the script that lays the library file out as pages of strict grids, a named section
                         a component, and reads it back
  stale --export <dir> [--write]
                         which showcase states were drawn in Figma from something the app no longer renders
  coverage               which members of the skin contract are not shown in the showcase or not drawn in Figma
  undeclared --export <dir> --skin <id>
                         which states the fuzzer brings a showcase item into that its catalog entry does not declare
  sheet --layers <dir> --skin <id> --out <file>
                         writes the script that lays one skin's drawn states out for a single screenshot
  fidelity --layers <dir> --sheet <png> --boxes <file>
                         how many pixels each drawn state differs from its web render, against the threshold
  screen --name <text> --out <file>
                         writes the script that reads a screen drawn from library instances, one frame per skin
  layout --screens <file> --skin <id> --layers <dir> --real <file>
                         judges one skin's frame of that screen: layout defects, each box against the real screen,
                         and what its author set by hand
  tokens --out <file> [--page <name>]
                         writes the script that makes the app's spacing, radii and font sizes Figma variables and
                         binds a page's equal values to them
  app --screens <list> --visits <dir> --out <dir>
                         draws the app's screens, as visits captured them, as pages of a design file
  twins --screens <list> --visits <dir> --out <file>
                         compares each screen on the iPhone with the same one in the browser, element by element
  judge --screens <list> --visits <dir> --out <file>
                         puts each such pair to three vision models at once and records what they name
  pack <script>... --out <dir>
                         packs written scripts into one file to upload and a short script a script that runs it
                         from the canvas, so an agent uploads a file where it would write every script out
  publish                publishes the library file from a container's browser, the commit and the changed names in
                         the description
  refresh --out <file> [--check]
                         writes the script that swaps a file's instances to the published version of their components,
                         or only reports the ones on an older version
  unpublished            what the library file holds that its published library does not
```

</details>

### `wf design app`

Draws the app's screens as pages of a design file, from what `wf ui crawl --targets` captured: two pages an area, one for the iPhone and one for the browser, with the same grid of states and skins. An iPhone's cell is the screenshot with a named layer an element; a browser's is rebuilt from its layers.

Usage: `wf design app --screens <list> --visits <dir> --out <dir> [--skins <id>,...] [--only <text>] [--verdicts <file>]`

Examples:

```sh
wf design app --screens .context/tmp/screens.json --visits .context/tmp/store/targets --out .context/tmp/app
```

<details><summary>Full help</summary>

```text
Usage: wf design app --screens <list> --visits <dir> --out <dir> [--skins <id>,...] [--only <text>] [--verdicts <file>]

Draws the app's screens as pages of a design file, from what visits of them captured. Each area of the app has two
pages, `<Area> · iOS` and `<Area> · Web`, with the same grid: a section a route, the route's states as columns, the
skins as rows. A section links to the same one on the other page. A cell is named `<route> · <state> · <skin> ·
<platform>`.

An iPhone's cell shows the screenshot, with a layer without ink over each element the phone listed, named by its test
id and label. A browser's cell is rebuilt from the layers the page was drawn from, by the generator that draws the
library; what only a picture can show (an image, a canvas) is the picture the visit kept. A state a visit did not
capture is an outline that says why; neither platform stands in for the other.

Each area also has `<Area> · Journeys · iOS` and `<Area> · Journeys · Web`: the first skin's cells in the order one is
reached from another, as the list's `links` say. An arrow an action, named and labelled by it and dashed where a
scenario or an address brings the screen up; the other ways on and the ways back are noted under their frame. The same
ways are links of the prototype, on the layer of the control.

  --screens  the screen list, as `wf ui chart --out` wrote it
  --visits   the `targets` folder of a store `wf ui crawl --targets` wrote, which holds `<platform>-<skin>/` for each
             visit made with `--build <skin>`; a visit that is not there leaves its row out
  --skins    the rows, in their order (default: tamagui,orca,rn,shadcn)
  --only     draw only the cells whose name holds this text; the pages are laid out whole
  --verdicts the record of `wf design judge`: its counts stand under each judged cell, and the cell carries the whole
             verdict as shared plugin data (`wf_design`, `verdict`). They come with the pages package alone
  --out      the directory the scripts and uploads go to

Result: {open, pages: {package, bytes, pictures, run}, packages: [the same each], journeys: {the same}, close, drawn, empty: [{cell, why}],
skipped}. An agent runs open.js through the Figma connector's use_figma, then takes the pages package and each other one
in turn: upload package.svg to the page open.js answered (upload_assets), then run run.js. Each package is under the
connector's 10 MB, and its run draws all it holds in one call. The journeys package comes last, as it copies what the
cells hold; its answer's `unlinked` names the ways no layer could carry. The pages can be laid out again at any time: what is
drawn stays, and the answer's `undrawn` lists the cells that hold nothing yet. `skipped` names what a browser showed
that the canvas cannot draw.
```

</details>

### `wf design capture`

Captures every showcase state the catalog declares, in one skin, from the showcase of a web export it serves itself, in an open browser session: the layer tree and a screen shot of each. It fails on the first state that never shows or never settles.

Usage: `wf design capture (--export <dir> | --url <showcase url>) --skin <id> --out <dir> [--scheme light|dark] [--device <name>] [--catalog <file>] [--timeout <ms>]`

Examples:

```sh
wf design capture --export frontend/mla-tamagui/dist --skin orca --out .context/tmp/shots/orca-dark
```

<details><summary>Full help</summary>

```text
Usage: wf design capture (--export <dir> | --url <showcase url>) --skin <id> --out <dir> [--scheme light|dark]
                        [--device <name>] [--catalog <file>] [--timeout <ms>]

Captures every showcase state the catalog declares, in one skin, from the showcase open in a browser session: for each
state the page <url>?item=<item>&skin=<skin>&state=<state> is opened, its specimen (test id ShowcaseSpecimen) awaited,
and its layers read until two reads in a row agree, since a page keeps changing for a moment after the specimen shows.
The first state that never shows, or never settles within 10 seconds, ends the run with its name.

  --export   a web export on disk (frontend/mla-tamagui/dist, built by `wf test prepare --web`): the run serves it on
             a free loopback port, as `wf test run` does, and captures its showcase route
  --url      the showcase route of an app someone else serves, instead of --export. A server that drops a script
             under parallel requests leaves the page as it was rendered ahead of time, with no specimen on it.
  --skin     the skin to show the states in
  --out      the directory the captures go to: <item>.<state>.json (as `wf browser layers --out` writes it) and
             <item>.<state>.png, the screen shot of the same page; for a state taller than the screen the screen is
             grown to the state's last row for the shot, since an app page cuts off what its screen does not show
  --scheme   light or dark: the appearance the states are shown in (the link gains &scheme=<it>, and the run's own
             session shows it). Without it a state shows in the appearance the app prefers, which is dark.
  --device   a browser session someone else opened, used as it is. Without it the run opens a headless session of the
             page alone, in the asked appearance, and closes it: the safe way. A session of your own must show the
             page alone (wf browser start-device --plain), or the run ends at the first state: in a phone frame the
             screen shot is of the frame. Open it in the asked appearance too (--color-scheme), since a browser
             follows its own colour scheme wherever a page asks the system for it.
  --catalog  the file declaring SHOWCASE_CATALOG (default: frontend/libraries/skin/src/core/showcase/catalog.ts in the
             repository); an item's states are read from its `states: [...]`
  --timeout  how long a state may take to show its specimen, in ms (default 20000)

Result: {skin, out, states, captured, layers}: `captured` lists <item>.<state> in the catalog's order, `layers` is
their layers added up. The directory is what --layers takes in `wf design stale`, `script`, `sheet`, `fidelity` and
`layout`.
```

</details>

### `wf design coverage`

Which members of the skin contract no showcase item shows, and which are shown and not drawn in the Figma library. It reads files only and never fails on a finding.

Usage: `wf design coverage [--contract <file>] [--showcase <dir>] [--catalog <file>] [--fingerprints <file>]`

Examples:

```sh
wf design coverage
```

<details><summary>Full help</summary>

```text
Usage: wf design coverage [--contract <file>] [--showcase <dir>] [--catalog <file>] [--fingerprints <file>]

How far the skin contract has come into the Figma library: which members no showcase item shows, and which are shown
and not drawn. A component enters the library only through a showcase item, so a missing member cannot be used in a
Figma screen yet. A member counts as shown when an item's source names it as `skin.<Member>`. It counts as drawn when
the catalog holds an item titled with its name that declares states, and the record holds every one of them as drawn,
for each recorded skin in the dark and the light appearance. It reads files only and never fails on a finding.

  --contract      the file declaring `export interface Skin` (default: frontend/libraries/skin/src/ports/Skin.ts)
  --showcase      the directory of showcase item sources (default: frontend/libraries/skin/src/core/showcase/items)
  --catalog       the file that declares SHOWCASE_CATALOG (default: the showcase's own)
  --fingerprints  the record of what was drawn (default: frontend/libraries/skin/figma/fingerprints.json)

Result: {members, shown, drawn, missing, undrawn}: the three counts, the names of the members without an item, and the
names of the members shown and not drawn, both in contract order.
```

</details>

### `wf design fidelity`

How far each state of the Figma library is from the web render, in changed pixels, against the recorded threshold. It exits 1 when a state is over it or missing.

Usage: `wf design fidelity --layers <dir> --sheet <png> --boxes <file> [--fingerprints <file>] [--out <dir>]`

Examples:

```sh
wf design fidelity --layers .context/tmp/shots/tamagui-dark --sheet .context/tmp/figma/sheet/tamagui.png --boxes .context/tmp/figma/sheet/tamagui.json
```

<details><summary>Full help</summary>

```text
Usage: wf design fidelity --layers <dir> --sheet <png> --boxes <file> [--fingerprints <file>] [--out <dir>]

How far each state of the Figma library is from the web render, in changed pixels. A state's web picture is its
element cut from the screen shot taken beside its capture; its Figma picture is its tile cut from the sheet's
screenshot. A pixel counts as changed the way the visual gate counts it (pixelmatch, 0.1 colour tolerance). A state
fails above the recorded threshold; the check passes when none fails and none is missing, and exits 1 when it does not.

Text is judged by its box, not its glyphs, as a golden test with a block font judges it: two renderers never draw the
same glyphs alike. Before the count, every text is painted over as a block of its own colour on both pictures: the
capture's text layers on the web one, the sheet answer's `texts` on the Figma one. Figma keeps a one-line text's box on
whole points, so the web's box grows to whole points the same way: away from the edge its alignment keeps, so on both
sides of a centred text; a wrapped text is drawn in the page's own box, so the web's stays as it is. Half a device pixel is nothing a block can show: a web text whose corner is within that of its Figma
text's stands on the same pixel. So a text that moved, changed size or colour, or wrapped differently counts, and how
its letters were drawn does not.

  --layers        a directory of <item>.<state>.json with <item>.<state>.png beside each: the capture (`wf browser
                  layers --id ShowcaseSpecimen --out`) and the screen shot of the same page (`wf browser
                  take-screenshot`)
  --sheet         the screenshot of the sheet `wf design sheet` laid out, at its full size
  --boxes         what the sheet script answered, saved as it is
  --fingerprints  the record that holds `threshold` (default: frontend/libraries/skin/figma/fingerprints.json in the
                  repository; 0.01 when there is none)
  --out           a directory for each state's crops: <item>.<state>.web.png and <item>.<state>.figma.png as they were
                  compared, text as blocks, and .web.drawn.png and .figma.drawn.png with the glyphs as drawn

Result: {threshold, states: [{state, width, height, texts, changed, share, glyphs}], failed, missing, pass}: `share` is
the changed share with text as blocks, which the threshold judges; `glyphs` is the share with the glyphs as drawn, for
the record only: a font with optical sizes (SF Pro) draws the sheet's enlarged text in its display cut, so it reads
higher than the library looks at its own size. `texts` counts the capture's texts. failed and missing list
<item>.<state>; a state is missing when it has no screen shot or no tile on the sheet.
```

</details>

### `wf design film`

Records the canvas of the published Figma library showing each node in turn, in the publishing browser, with no window on the screen. Crop it before it goes anywhere public: the picture holds the account.

Usage: `wf design film --nodes <id>,<id> --record <file.mp4> [--file <key>] [--profile <name>]`

Examples:

```sh
wf design film --nodes 23:1030,34:944 --record .context/tmp/film.mp4
```

<details><summary>Full help</summary>

```text
Usage: wf design film --nodes <id>,<id> --record <file.mp4> [--file <key>] [--profile <name>]

Records the canvas showing each node in turn, in the container's browser that `wf design publish` uses, with no window
on the screen. The picture holds the editor's panels and the account, so crop it before it goes anywhere public.

  --nodes         node ids to show, in order, for example 23:1030,34:944
  --record        where the video is written (needs ffmpeg)
  --file          the file's key (default: `file` in the record)
  --profile       the browser profile that holds the sign-in (default: figma-student)
  --fingerprints  the record that names the library file

Result: {filmed, recording, pass}.
```

</details>

### `wf design judge`

Puts each of the app's screens on the iPhone beside the same screen in the browser to three vision models at once and records the differences they name. Advice only: nothing fails on it, and a pair is judged again only when a picture changed.

Usage: `wf design judge --screens <list> --visits <dir> --out <file> [--skins <id>,...] [--only <text>] [--jobs <n>]`

Examples:

```sh
wf design judge --screens .context/tmp/screens.json --visits .context/tmp/store/targets --out .context/tmp/verdicts.json
```

<details><summary>Full help</summary>

```text
Usage: wf design judge --screens <list> --visits <dir> --out <file> [--skins <id>,...] [--only <text>] [--jobs <n>]

Puts each of the app's screens on the iPhone beside the same screen in the browser to three vision models at once, and
records the differences they name, each as `platform style` or `likely defect`. It is advice: nothing fails on it.

The models are the first three automatic ones of different subscriptions in `wf rca models --job judge:vision`, cheapest
first. One that gives no answer within three minutes is replaced by the next that fits, and after two in a row it is not
asked again. Two have to answer before a pair counts as judged.

A place is an element two answers name by the same id, or by ids whose boxes mostly cover each other. It is `agreed` when
at least two models name it, and a likely defect when two call it one.

  --screens  the screen list, as `wf ui chart --out` wrote it
  --visits   the `targets` folder of a store `wf ui crawl --targets` wrote, with `ios-<skin>/` and `browser-<skin>/`
  --skins    the skins to judge (default: tamagui,orca,rn,shadcn)
  --only     judge only the screens whose name holds this text
  --jobs     how many pairs at once (default 3, which are nine questions; the service stops answering at about ten)
  --out      the record: {schema: "design-verdicts/1", pairs: [{screen, id, skin, of, models, places: [{element, agreed,
             kind, said: [{model, kind, difference}]}]}]}. It is read first and written after each pair, so a run that was
             stopped goes on where it was, and a pair is judged again only when a picture or the question changed

Result: {verdicts, judged, kept, unjudged, likelyDefects, platformStyle, byOneOnly, gaveUpOn, noAnswers, unpaired}.
`wf design app --verdicts <file>` writes the verdicts under the frames.
```

</details>

### `wf design layout`

Judges one skin's frame of a screen drawn in Figma from library instances: layout defects read from its geometry, and each instance's box and the layers inside it against the same component of the real screen. It exits 1 when the screen does not pass.

Usage: `wf design layout --screens <file> --skin <id> --layers <dir> --real <file> [--base <skin> --base-layers <dir>] [--tokens <file>] [--figma-shot <png> --real-shot <png>]`

Examples:

```sh
wf design layout --screens .context/tmp/figma/screen/answer.json --skin orca --layers .context/tmp/shots/orca-dark --real .context/tmp/screens/problem-list.orca.json
```

<details><summary>Full help</summary>

```text
Usage: wf design layout --screens <file> --skin <id> --layers <dir> --real <file> [--base <skin> --base-layers <dir>]
                       [--tokens <file>]
                       [--figma-shot <png> --real-shot <png>]

Judges one skin's frame of a screen drawn in Figma from library instances, from its geometry alone: nobody looks at
it. It exits 1 when the screen does not pass.

  --screens     what the script of `wf design screen` answered, saved as it is
  --skin        the skin to judge: the frame whose instances all resolve to it
  --layers      that skin's captures: a directory of <item>.<state>.json, each written by `wf browser layers --id
                ShowcaseSpecimen --out`. They say what each instance was drawn from: which layer is the component,
                which are tap targets, and which neighbours stood apart
  --real        the layers of the real screen in that skin (`wf browser layers --id <the screen's test id> --out`)
  --base        the skin the others are compared with (default: tamagui, the skin the app ships in); the base's own
                frame is judged without that comparison
  --base-layers the base's captures, wanted for any other skin: they say what the base's tap targets are
  --tokens      the token source that names the token of a value set by hand (default: the app's, as in `wf design
                tokens`)
  --figma-shot, --real-shot
                the frame's screenshot and the real screen's, the second at that size or a whole multiple of it (a
                device's shot at 3 pixels a point: each block of them is averaged into its point). How many pixels
                differ is reported as a number and judges nothing

Result: {screen, skin, base, skins, instances, layers, overflow, overlap, clippedText, textPastParent, smallTargets,
targetsUnderLimit, order, shape, boxes, worst, inside, missing, unmatched, unbound, foreign, pixels,
limits: {box, tap}, pass}. A defect is a row in one of these:
  overflow      {layer, by: [across, down]}: it stands past the screen's edges, other than the way an ancestor scrolls
  overlap       {a, b, by} between neighbours the author placed in one flow, or {in, a, b, by} inside an instance
                between neighbours that stood apart in its capture
  clippedText   {in, text, by}: a text past its parent's sides by more than a point that is not so in the base
                (textPastParent lists every such text of this frame, the base's too, and judges nothing)
  smallTargets  {in, target, size, base}: a button, tab, link, checkbox, switch or menu item under `limits.tap`
                points that the base draws larger (`base` is its size there, null when the base has no such
                target). The check sees the drawn box and no hit slop, so a target the app itself draws under the
                limit is no defect of the skin (targetsUnderLimit lists every one of this frame, the base's own
                frame too, and judges nothing)
                A target is the same one in two skins by its accessible label, else its test id, else its name
  order         {at, here, base}: the first place where the instances' order differs from the base's
  shape         an instance whose layers no longer match its capture, or whose state has none: redraw the library
  inside        {in, layer, figma, app, off}: a layer of an instance more than `limits.box` points from the same layer
                of the app's component, each read from its component's corner; the outermost of a branch only. A
                text is left out, and a layer that is a component of its own is compared and not entered: a slot
                may hold another component in the app than in the showcase state
  missing       an instance whose component the real screen does not have at that place
  unbound       {layer, what, value, follows, token}: a fill, stroke, gap, padding or radius of a frame the author
                placed that follows no variable generated from the code (Space, Radius, Font size, Scheme, Skin), or
                `layout` `none` for a frame that holds layers without auto-layout. `follows` is the other variable
                it follows, if any; `token` the variable that holds the value, null when no token does. The screen
                frame's own padding is the device's safe area and is left out
  foreign       {layer, type}: a placed layer that is neither frame nor instance, so no library component
boxes holds {component, figma, app, off} for each instance: the box of its component layer, the box of the same
component on the real screen (the nth of its name with the nth), and the most one of the four numbers is off; `worst`
is the largest `off`. `unmatched` counts, by component, what the real screen has beyond the frame (rows further down a
list). pass: no defect row, one skin in the frame, and worst within `limits.box` points.
```

</details>

### `wf design pack`

Packs scripts already written into one file an agent uploads, with a short script per script that runs it from the canvas: the agent writes about 1,500 characters a script into a call where it would otherwise write the script itself, up to 45,000.

Usage: `wf design pack <script>... --out <dir>`

Examples:

```sh
wf design pack .context/tmp/figma/scripts/tamagui-01.js .context/tmp/figma/scripts/tamagui-02.js .context/tmp/figma/structure.js --out .context/tmp/figma/packed
```

<details><summary>Full help</summary>

```text
Usage: wf design pack <script>... --out <dir>

Packs scripts already written (wf design script, structure, sheet, tokens) into one file that is uploaded, so an agent
uploads a file where it would otherwise have to write every script out in a call of its own. Figma imports the upload
as text layers on a page of its own, `.transport`, and a short script a script runs each from there.

  <script>  the scripts, in the order they are to run
  --out     the directory the package and its scripts go to

In the directory:

  open.js        makes the page `.transport`, or empties it, and answers {page}: its id
  package.svg    the upload: ask the connector's upload_assets for one address with that page as currentPageId, and POST
                 the file there as image/svg+xml
  NN-<name>.js   runs the script of that name from the page and answers what the script answers; it fails when the
                 page holds no such script, or another one than was packed
  all.js         runs every one of them in one call, for as many as the canvas draws before a call is cut off
  close.js       removes the page

Result: {package, type, bytes, open, runs: [{script, of, chars}], all, close}: `runs` are the short scripts in their order,
each with the script it runs.
```

</details>

### `wf design publish`

Publishes the library file from a browser inside a Linux container, so that no window can show on the screen, with the commit and the changed names in the description. Figma has no call for publishing; the version-history entry is the version.

Usage: `wf design publish [--file <key>] [--profile <name>] [--fingerprints <file>] [--record <file.mp4>] [--sign-in]`

Examples:

```sh
wf design publish
```

<details><summary>Full help</summary>

```text
Usage: wf design publish [--file <key>] [--profile <name>] [--fingerprints <file>] [--record <file.mp4>] [--sign-in]

Publishes the library file: opens it in a browser inside a Linux container, opens Assets > Libraries > Publish, reads
the changes the dialog lists, writes the commit and the changed names into the description and presses Publish. It then
waits for the entry in the file's version history that opens with that description. No window can show on the screen:
the browser is windowed on a screen of the container's own (Figma refuses a headless browser), and the run ends by
quitting it, which removes the container. Figma has no call for publishing and gives no version number: the history
entry is the version, and rolling back is restoring an older entry and publishing again. With nothing unpublished it
presses nothing.

It needs a container runtime (OrbStack or Docker) and runs the stock image mcr.microsoft.com/playwright as it is; no
image is built. The Figma sign-in is saved in the browser's profile, a volume of the runtime named wf-design-<profile>,
outside the repository. A signed-out browser ends the run with "sign in once".

  --file          the library file's key (default: `file` in the record)
  --profile       the browser profile that holds the sign-in (default: figma-student)
  --fingerprints  the record that names the file (default: frontend/libraries/skin/figma/fingerprints.json)
  --record        record the browser's page during the publish to this file. It shows the signed-in account's name: look
                  before it goes anywhere public. Needs ffmpeg
  --sign-in       instead of publishing: open the container's browser on Figma's sign-in page, show it through the
                  viewer of `wf secret login show` and print `sign in to Figma at <link>` on stderr (a tailnet https
                  link when this machine is on a tailnet, so a phone reaches it), wait up to twelve hours until
                  Figma is signed in there, then quit the browser; the link says "Signed in" from then on. It holds its own
                  token: give it to the owner, never to an issue, a commit or a log

Result: {published, commit, description, history, changes}: `published` counts the changes, `changes` lists each as
{group, name, change}, `description` is what was written, and `history` is the version-history entry found for it. With
nothing to publish `published` is 0 and `description` and `history` are null. With --record also
`recording`, the file or null. With --sign-in: {signed_in}, the profile.
```

</details>

### `wf design refresh`

Writes the Figma script that brings a file that uses the library to its published version: it imports every used component again and swaps the instances on an older version, or with `--check` only reports them.

Usage: `wf design refresh --out <file> [--check]`

Examples:

```sh
wf design refresh --out .context/tmp/figma/refresh.js
wf design refresh --out .context/tmp/figma/behind.js --check
```

<details><summary>Full help</summary>

```text
Usage: wf design refresh --out <file> [--check]

Writes the script that brings a file that uses the library to the library's published version. Figma leaves an instance
on the version of its component it was placed from, also after a publish, until someone takes the update. The script
looks up every instance on every page whose component comes from a library, imports each of those components again by
its key, and swaps each instance on an older version to the new one. An instance keeps its place, its name and what was
set on it by hand. It also reads each one back. One script serves every file, and a second run finds nothing to swap.

Run it in each file that uses the library after `wf design publish`, never in the library itself.

  --out    the file the script goes to
  --check  the script swaps nothing and only reports

Result: {script, chars, check}. An agent runs the script through the Figma connector's use_figma with the key of the
file to refresh. It answers {check, instances, components, swapped, old, unavailable}: how many instances come from a
library and of how many components, `swapped` the instances brought up to date by component, `old` each instance still
on an older version as {page, id, name, component}, and `unavailable` each one whose component Figma cannot import, with
its reason as `why`. `old` is empty after a run without --check. Figma goes on importing a component its library removed
where a file already holds it, so such an instance counts as current.
```

</details>

### `wf design screen`

Writes the Figma script that reads a screen drawn from library instances, one frame per skin, for `wf design layout` to judge. The script changes nothing.

Usage: `wf design screen --name <text> --out <file> [--page <name>]`

Examples:

```sh
wf design screen --name "Problem list" --out .context/tmp/figma/screen/read.js
```

<details><summary>Full help</summary>

```text
Usage: wf design screen --name <text> --out <file> [--page <name>]

Writes the Figma Plugin API script that reads a screen drawn from library instances: every frame of the page whose name
starts with <text>, one per skin. The script reads and changes nothing.

  --name  how the screen's frames start, e.g. "Problem list" for "Problem list / orca"
  --out   the file the script goes to
  --page  the Figma page the screens are on (default: Exploration)

Result: {script, chars, page, name}. An agent runs the script through the Figma connector's use_figma and saves the
answer as it is: {page, screens: [{name, id, skins, size: [width, height], layers, uses, foreign}]}. `skins` lists the
Skin its instances resolve to, one when the frame is drawn in one skin. `layers` holds the visible frames, instances
and texts in reading order, each [parent's place in the list or -1, kind, name, x, y, width, height, more], boxes
from the frame's corner. Kind `i` is an instance the screen's author placed, with more = [component set, State, Skin,
flags]; `f` is a frame, with more = flags when it has any; `t` is a text, with more = its first 24 characters. Flags:
`c` it hides what overflows, `v` and `h` it scrolls that way, `a` it is placed out of its parent's flow. A frame the
author placed is followed by its uses when it has any, and `uses` holds the screen frame's own: each [fill | stroke |
gap | padding | radius | layout, the value, the variable it follows as <collection>/<name> or ""], `layout` with
`none` for a frame that holds layers without auto-layout. `foreign` lists [name, type] of each placed layer that is
neither frame nor instance. `wf design layout` judges that answer. The script is TypeScript: Node 22.13 or later
(WF_NODE, else node on the PATH) reads it.
```

</details>

### `wf design script`

Packs captured layer trees into Figma Plugin API scripts that draw them as component sets, one variant per showcase state. An agent runs each script, in order, through the Figma connector's use_figma; a set or variant already on the page is redrawn in place.

Usage: `wf design script --layers <dir> [--light <dir> [--bind] | --arrange] --skin <id> --out <dir> [--page <name>] [--font <family>] [--max-chars <n>]`

Examples:

```sh
wf browser layers --id ShowcaseSpecimen --out .context/tmp/layers/tamagui-dark/search-pill.empty.json
wf design script --layers .context/tmp/layers/tamagui-dark --skin tamagui --out .context/tmp/figma/scripts
```

<details><summary>Full help</summary>

```text
Usage: wf design script --layers <dir> [--light <dir> [--bind] | --arrange] --skin <id> --out <dir>
                       [--page <name>] [--font <family>] [--max-chars <n>] [--fingerprints <file>]

Packs captured layer trees into Figma Plugin API scripts that draw them as component sets, one variant per showcase
state. An agent runs each script, in order, through the Figma connector's use_figma. A set or variant that is already on
the page is redrawn in place, so its instances keep pointing at it.

  --layers     a directory of <item>.<state>.json, each written by `wf browser layers --id ShowcaseSpecimen --out`
  --light      the same states captured in the light appearance (`wf design capture --scheme light`), --layers then
               being the dark ones: each paint becomes a pair of colours and is bound to a variable (below)
  --bind       with --light: a state Figma already holds as captured (its fingerprint is the recorded one) is not
               redrawn, only its paints are bound, layer for layer; the other states are drawn
  --arrange    a state Figma already holds as captured is not redrawn: only its auto-layout is switched on (below);
               the other states are drawn. Not with --bind: binding paints is a run of its own
  --skin       the skin the captures show; every variant is named `Skin=<id>, State=<state>`
  --out        where the scripts go: <skin>-01.js, <skin>-02.js, ...
  --page       the Figma page the sets go on (default: Components)
  --font       the font family every text is set in; the file must be able to load it (default: the family the
               captures were set in, the system font as SF Pro, or Inter when they hold no text)
  --max-chars  the longest script, in characters (default 45000: the connector takes 50000)
  --fingerprints  the record --bind and --arrange read (default: the repository's, which `wf design stale --write` keeps)

An item's states stay in one script. Its set's fill is bound to the colour variable `backdrop` of the variable
collection `Skin`, which the run creates if the file lacks it: a mode per skin, holding the skin's name (`skin`) and the
backdrop its states were captured on. A set so shows the backdrop of the skin whose mode it stands in, whichever skin
was drawn last. After every run
the sets on the page are stacked top to bottom, so a set that gained variants pushes the ones below it down. Boxes are
snapped to device pixels the way the browser paints them and placed, each holding on to its parent's edges (both when
it fills the parent inside its padding and border or grows along a flex row or column, the middle when centred, else
the nearer one; text and icons keep their size).

A box the page laid out as a flex row or column without wrapping then becomes an auto-layout frame, innermost first:
its direction, gap, padding (a border included), alignment, the boxes that fill it or stand out of its flow, and
hugging where its content sizes it. The canvas lays the frame out itself, and the auto-layout is kept only where every
box in it stays on the device pixels it was drawn on; a frame that hugs is tried at its drawn size before it is given
up. A frame that fails stays placed with its pins and is named: the page held something the capture does not (a
margin, a spacer, a box centred on half a device pixel). So the picture of a variant is the same with and without its
auto-layouts, and an instance that is resized or whose text changes reflows where the frames are auto-layouts.

Each box that holds only one text, however deep, then takes that text's size: a centred label and a single line beside other
content widen their boxes, other text keeps their width and grows them down (a single line widens them where that
moves something). A
variant where either would move what was drawn stays as it was and is named in `stiff`. Every text of a set is a text property of it, named after what it showed and shared by the variants
that show the same, so an instance keeps what was typed into it when it is swapped to another skin or state.

SF Pro text gets the letter spacing the system font gives its size, which Figma's SF Pro leaves out, and on top of
it the letter spacing the page set. A shape of an icon fainter than its colour is faded as a layer, since a bound paint is drawn at its variable's alpha; a shape whose fill and stroke are faint by different amounts stays unbound and is listed in uneven. Text the page
set in a named family keeps it; a fixed-width family the canvas cannot load (Menlo, SF Mono) is set in Roboto Mono and
spaced out to the page's width, and the script's answer names it in `standIns`.
A field's text keeps the box of its field and widens with it, a text area's on the line height its box gives each line
it holds, as text on more than one line keeps its own width. Text in tabular numerals, which the Plugin API cannot
switch on, is spaced out to the width the page gave it. Figma keeps a one-line text's box on whole points: where it
sets a text in its own font one point off the point the page's width reaches, the text is spaced to that point; a
wider gap is left as it is, to show as a difference. A border takes one stroke colour, its first side's; a side in
another colour is drawn as an inner shadow as deep as the side is wide, which shows on a filled box only. A box's
shadows are drawn as its effects, under it or inside it, each in the pair of colours its two appearances give it; one
that neither appearance colours is left out. A paint the script cannot carry yet (backdrop filter, background image, a
shadow under a box with no fill or on an icon, a border in two colours on a box with no fill, and a canvas, image,
video or iframe) is named in `skipped`.

With --light the run keeps a variable collection `Scheme` with the modes `Dark` and `Light`, and in it one colour
variable `<skin>/<name>` per pair of a dark and a light colour, alpha included. A pair takes the name of the swatch
of the showcase item `colors` that shows it (`Color-colors.bgBase` gives `colors/bgBase`), else
`unnamed/<dark hex>_<light hex>` with `-<alpha %>` after a hex that is not opaque. Every fill, border, text and icon
line is bound to its pair's variable, and the skin's `backdrop` becomes an alias of its pair, so a frame set to the
Light mode shows the light appearance. Both captures must hold the same states drawn with the same layers; the first
that differs ends the run with its name. Fingerprints are of the dark capture alone.

Result: {scripts: [{path, chars, sets}], states, skin, page, font, skipped}, with --light {colours, bound}: the names
of the pairs, and the states that are only bound; with --arrange {arranged}: the states that are only arranged. A
script returns {page, sets: [{name, id, created, variants: [{name, id, created, width, height}]}], texts: [{variant,
text, web, figma}], standIns, unbound, uneven, stiff, arranged: {frames, placed, unlike, off}}: the ids to keep, each text's width in
the web render beside its width in Figma, the families stood in for, the variants --bind could not bind because Figma holds other layers than the capture
(draw those without --bind), the icons that hold an uneven shape as `<set>/<variant>/<layer>`, and the auto-layouts: how many frames have one now, the frames that stay placed as
`<set>/<variant>/<layer path> <points a box moved>`, the variants --arrange found with other layers than the capture
(draw those), and the farthest a box of a kept auto-layout moved, in points. The builder is TypeScript: Node 22.13
or later (WF_NODE, else node on the PATH) reads it.
```

</details>

### `wf design sheet`

Writes the script that lays one skin's drawn states out in Figma for a single screenshot, at the scale the captures were taken at.

Usage: `wf design sheet --layers <dir> --skin <id> --out <file> [--page <name>]`

Examples:

```sh
wf design sheet --layers .context/tmp/shots/tamagui-dark --skin tamagui --out .context/tmp/figma/sheet/tamagui.js
```

<details><summary>Full help</summary>

```text
Usage: wf design sheet --layers <dir> --skin <id> --out <file> [--page <name>] [--scheme light|dark]

Writes the Figma Plugin API script that lays one skin's drawn states out for a single screenshot: a detached copy of
each variant at the scale the captures were taken at, clipped to whole pixels on the backdrop its web render stood on.
A copy and not an instance, since Figma moves the layers of a rescaled instance by up to a pixel. The sheet goes on the
page `Fidelity sheet (generated)`, which every run replaces.

The tiles stand in rows 4,096 pixels wide, or 8,192, 16,384 or 32,768 wide when the sheet would otherwise be taller
than the 32,768 pixels a side Figma renders in one picture (a larger one comes back scaled down); the script fails
when no width fits.

  --layers  a directory of <item>.<state>.json, each written by `wf browser layers --id ShowcaseSpecimen --out`
  --skin    the skin the captures show
  --out     the file the script goes to
  --page    the Figma page the library is on (default: Components)
  --scheme  the mode of the collection `Scheme` the sheet stands in, so paints bound by `wf design script --light`
            show that appearance; --layers is then the capture of the same appearance. Without it the sheet is
            set to no mode, and a bound paint shows the mode its page gives it.

Result: {script, chars, states, skin, page, sheet, scale, scheme}. An agent runs the script through the Figma
connector's use_figma and saves the answer as it is: {page, sheet, scale, width, height, boxes: {<item>.<state>:
[x, y, width, height]}, texts: {<item>.<state>: [[x, y, width, height, colour]]}, missing}. `sheet` is the node to
screenshot at `width` by `height`; `texts` gives each visible text's box from its tile's corner and its colour,
which `wf design fidelity` judges text by: the box the text has in the library, times the scale, since Figma lays a
scaled text out again and narrower; `missing` lists the states Figma does not hold. The script is TypeScript: Node
22.13 or later (WF_NODE, else node on the PATH) reads it.
```

</details>

### `wf design stale`

Which showcase states the Figma library is behind on: a fingerprint per captured state, compared with the recorded one. With `--export` it captures every recorded skin from the web export itself, in one call. It reports and never fails on a finding.

Usage: `wf design stale --export <dir> [--skin <id>] [--out <dir>] [--fingerprints <file>] [--write]`, `wf design stale --layers <dir> --skin <id> [--fingerprints <file>] [--write]`, `wf design stale --sources`

Examples:

```sh
wf design stale --export frontend/mla-tamagui/dist
wf design stale --sources
wf design stale --layers .context/tmp/layers/tamagui-dark --skin tamagui
wf design stale --layers .context/tmp/layers/tamagui-dark --skin tamagui --write
```

<details><summary>Full help</summary>

```text
Usage: wf design stale --export <dir> [--skin <id>] [--scheme light|dark] [--out <dir>] [--fingerprints <file>] [--write]
       wf design stale --layers <dir> --skin <id> [--scheme light|dark] [--fingerprints <file>] [--write]
       wf design stale --sources [--fingerprints <file>]

Which showcase states the Figma library is behind on. Each captured state gets a fingerprint of everything it would
draw, one in the dark appearance and one in the light; a state is stale when its fingerprint differs from the recorded
one, new when none is recorded, gone when it is recorded but no longer captured. It reports and never fails on a
finding.

With --export the check is one call and needs no browser session: it serves the web export and, for the dark
appearance and then the light, opens a headless session of its own that shows it, captures every declared state in
each recorded skin as `wf design capture --scheme` does, compares, and closes the session. With --layers it compares
captures already on disk, one skin in one appearance a call.

With --sources nothing is captured: it says whether the files the showcase is rendered from changed since the library
was recorded, by one hash over the record's `sources.roots` (tests and build output aside). That answer is the same on
every machine, which a capture is not: the showcase sets its text in the system font, so only a machine with the fonts
Figma is drawn with (a Mac) can name the stale states. CI runs this one and reports it.

  --export        a web export on disk (frontend/mla-tamagui/dist, built by `wf test prepare --web`). Nothing else may
                  replace the directory during the run: an EAS Update exports into the same one.
  --skin          the skin the captures show; with --export, the one skin to capture instead of every recorded one
  --scheme        light or dark: the appearance the captures show (default: dark); with --export, the one appearance
                  to capture instead of both
  --out           with --export, a directory that keeps the captures, as <out>/<scheme>/<skin> (default: a temporary
                  one)
  --layers        a directory of <item>.<state>.json, as `wf design capture` or `wf browser layers --out` writes them
  --fingerprints  the record (default: frontend/libraries/skin/figma/fingerprints.json in the repository); it also
                  holds `threshold`, the share of pixels a Figma component may differ from the web render
  --write         record the captures as drawn, after their states were redrawn in Figma; with --export and neither
                  --skin nor --scheme it records the source hash too
  --catalog, --timeout   with --export, as in `wf design capture`

Result with --export: {behind, skins: [{skin, scheme, states, stale, new, gone}], sources, fingerprints, written}: one
entry a skin in each appearance, dark first, and `behind` counts the stale, new and gone states of all of them. With
--layers: {skin, scheme, states, stale, new, gone, sources, fingerprints, written}. stale, new and gone list
<item>.<state>. The record holds the dark fingerprints under `skins` and the light ones under `light`. `sources` is {changed, hash, recorded, files}, there
when the record names roots, and all that --sources returns besides fingerprints and written.
```

</details>

### `wf design structure`

Writes the script that lays the library file out and reads it back: a named section per component holding a strict grid, its showcase states the rows, the page deciding the columns (skins on the sets page and the two Compare pages, Dark beside Light on a skin's page).

Usage: `wf design structure --layers <dir> --out <file> [--skins <id,id,...>] [--page <name>] [--check]`

Examples:

```sh
wf design structure --layers .context/tmp/layers/tamagui-dark --out .context/tmp/figma/structure.js
wf design structure --layers .context/tmp/layers/tamagui-dark --out .context/tmp/figma/check.js --check
```

<details><summary>Full help</summary>

```text
Usage: wf design structure --layers <dir> --out <file> [--skins <id,id,...>] [--page <name>]
                           [--on <page,page,...>] [--check]

Writes the script that lays the library file out and reads it back. Every component becomes a named section holding a
strict grid: its showcase states are the rows, and the page decides the columns.

  the sets page       the component set itself, a column a skin (App, Orca, RN, shadcn), each column on its skin's
                      backdrop; the variants keep their names, `Skin=<id>, State=<state>`
  a page a skin       instances of that skin's variants, Dark beside Light
  Compare · Dark,     instances of every skin's variants in that appearance, a column a skin
  Compare · Light

A section's heading links to the same component on every other page. An instance stands in a frame set to its skin's
mode of the collection `Skin` and its appearance's mode of `Scheme`, so the page needs the sets drawn from both
appearances first (wf design script --light). Run it after every `wf design script` run: a redrawn set is laid out as a
strip again, and a new one stands outside a section.

  --layers  one skin's captured states (wf design capture): they name the components and their states, in order
  --out     where the script goes
  --skins   the skins, in the order of their columns (default: tamagui,orca,rn,shadcn)
  --page    the page that holds the component sets (default: Components)
  --on      the script lays out and reads only these pages: a large file takes one script a page, or Figma ends the run
  --check   the script lays nothing out and only reads the file back

Result: {script, chars, pages, components, cells, check}: the pages in their order, and how many components and grid
cells the plan holds. The script answers {drawn, pages: [{name, sections, cells}], findings: [{page, section, what}]}:
what it found on each page, and everything that is not as planned, such as a missing page, section, cell, label or
link, a cell that shows another variant or stands in another mode, a column or row that is not one line or runs into
the next, a set outside a section, and a section that is no component of the plan. It reports and never fails on a
finding.
```

</details>

### `wf design tokens`

Writes the Figma script that makes the app's spacing, radii and font sizes Figma variables, gives the Skin collection each theme colour as one that follows the skin, and binds a page's equal values to the tokens.

Usage: `wf design tokens --out <file> [--page <name>] [--tokens <file>]`

Examples:

```sh
wf design tokens --out .context/tmp/figma/tokens/library.js
wf design tokens --page Exploration --out .context/tmp/figma/tokens/exploration.js
```

<details><summary>Full help</summary>

```text
Usage: wf design tokens --out <file> [--page <name>] [--tokens <file>]

Writes the Figma Plugin API script that makes the app's numeric tokens Figma variables: the collections Space, Radius
and Font size hold the token source's `space`, `radius` and `size`, one variable a token, and nothing else. A variable
the source no longer has is removed, one whose value changed is set, a new one is added after the ones already there.
A token key's full stop is written as an underscore (`space/0_5`): Figma takes none in a name.

It also gives the Skin collection one colour for each colour every skin's theme names (`compact/background`): in a
skin's mode it follows that skin's own colour of the Scheme collection (`orca/compact/background`), so a screen frame
bound to it changes with its skin. A colour some skin lacks is not made and is named as partial.

The script then binds one page's values to those variables: each gap and padding of an auto-layout frame, each corner
radius and each font size that equals a token follows that token's variable, the first the source declares when two
hold the value. An instance is left as its component draws it. A value no token holds stays as it is and is counted.

  --out     the file the script goes to
  --page    the Figma page whose values are bound (default: Components)
  --tokens  the token source (default: frontend/libraries/tamagui-design-system/src/core/theme/tokens.ts in the
            repo): a file that declares the three groups as `<key>: <number>` literals

Result: {script, chars, page, tokens, collections: [{collection, variables}]}. An agent runs the script through the
Figma connector's use_figma, once a page. It answers {collections: [{collection, variables, created, changed,
removed}], skin: {variables, created, partial}, page, bound, newly, offToken, resized}: `bound` counts the values that
follow a variable, `newly` those of them this run bound, `offToken` counts by group (space, radius, size) and value
what no token holds, and `resized` names each layer whose box changed when it was bound (none is expected). The script
is TypeScript: Node 22.13 or later (WF_NODE, else node on the PATH) reads it.
```

</details>

### `wf design twins`

Compares each of the app's screens on the iPhone with the same screen in the browser, element by element on test ids: what is missing, hidden, or has another size or place.

Usage: `wf design twins --screens <list> --visits <dir> --out <file> [--skins <id>,...] [--only <text>]`

Examples:

```sh
wf design twins --screens .context/tmp/screens.json --visits .context/tmp/store/targets --out .context/tmp/twins.json
```

<details><summary>Full help</summary>

```text
Usage: wf design twins --screens <list> --visits <dir> --out <file> [--skins <id>,...] [--only <text>]

Compares each of the app's screens on the iPhone with the same screen in the browser, element by element, from what
visits captured. Elements are matched on their test id. A finding is an element that is `missing on the iPhone`, `missing
on the web` or `hidden on the iPhone`, or one with another `size` or `place`: more than 4 points and 2 percent off. What
moved with its holder, or with what stands above it, is no finding, so a button that is taller is one and the rows it
pushes down are none. Parts of a control, what another layer covers and the keyboard are left out.

  --screens  the screen list, as `wf ui chart --out` wrote it
  --visits   the `targets` folder of a store `wf ui crawl --targets` wrote, with `ios-<skin>/` and `browser-<skin>/`
  --skins    the skins to compare (default: tamagui,orca,rn,shadcn)
  --only     compare only the screens whose name holds this text
  --out      the report: {schema: "design-twins/1", elements, screens, unpaired}. `elements` holds each finding once with
             how many screens have it, most first: one on many screens has one cause. `screens` holds them screen by screen

Result: {report, compared, alike, matched, different, most: the ten findings on most screens, unpaired: [{screen, why}]}.
Nothing fails on a finding.
```

</details>

### `wf design undeclared`

Which states the fuzzer brings a showcase item into that its catalog entry does not declare. It crawls every declared state from its own page in a web export and reports each screen it reaches that no declared state of the same item starts on. A report: nothing fails on it.

Usage: `wf design undeclared --export <dir> --skin <id> [--item <id>] [--max-actions <n>] [--out <dir>] [--catalog <file>]`

Examples:

```sh
wf design undeclared --export frontend/mla-tamagui/dist --skin tamagui
wf design undeclared --export frontend/mla-tamagui/dist --skin tamagui --item menu-panel --out .context/tmp/undeclared
```

<details><summary>Full help</summary>

```text
Usage: wf design undeclared --export <dir> --skin <id> [--item <id>] [--max-actions <n>] [--out <dir>]
                           [--catalog <file>]

Names the states a showcase item can be brought into that the catalog does not declare. The fuzzer (`wf ui crawl`)
crawls every declared state from its own page, <export>/showcase?item=<item>&skin=<skin>&state=<state>, trying each
named control it sees, in a headless session this run opens and closes. A screen it reaches is declared when some
declared state of the same item starts on that screen: an opened menu is fine once the item declares its open state.
Screens are told apart as the fuzzer tells them apart, by the elements on the page and the controls offered, so a
state that differs in colour alone is not seen. Nothing fails on the list: it is a report.

  --export       a web export on disk (frontend/mla-tamagui/dist, built by `wf test prepare --web`), served by the run
  --skin         the skin to show the states in
  --item         crawl the states of this showcase item only
  --max-actions  how many controls one state's crawl may try (default 12)
  --out          keep the fuzzer's catalog and store (graphs, observations) in this directory
  --catalog      the file declaring SHOWCASE_CATALOG (default: frontend/libraries/skin/src/core/showcase/catalog.ts in
                 the repository)

Result: {skin, states, screens, undeclared, left, untried, out}. `states` counts the declared states crawled and
`screens` the different screens their controls led to. `undeclared` and `left` list {item, from, via, screen}: the
declared state the crawl started from, the controls it used in order, and the fuzzer's name for the screen. `left`
are the controls that led off the showcase page. `untried` counts the controls a crawl did not get to try: covered
by an open menu, or beyond --max-actions.
```

</details>

### `wf design unpublished`

What the library file holds that its published library does not, read from the file's publish dialog. It reports and never fails on a finding.

Usage: `wf design unpublished [--file <key>] [--profile <name>] [--fingerprints <file>]`

Examples:

```sh
wf design unpublished
```

<details><summary>Full help</summary>

```text
Usage: wf design unpublished [--file <key>] [--profile <name>] [--fingerprints <file>]

What the library file holds that its published library does not: opens the file's publish dialog in the container's
browser, as `wf design publish` does and with no window on the screen, reads the changes it lists and cancels.
It reports and never fails on a finding.

  --file          the library file's key (default: `file` in the record)
  --profile       the browser profile that holds the sign-in (default: figma-student)
  --fingerprints  the record that names the file (default: frontend/libraries/skin/figma/fingerprints.json)

Result: {unpublished, changes}: the count, and each change as {group, name, change}, for example
{"group": "Variable collections", "name": "Space", "change": "Added"}.
```

</details>

### `wf bucket`

A blob store of your own: any always-on host can serve the objects the build cache and the verification artifacts keep

Usage: `wf bucket [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf bucket [options] [command]

A blob store of your own: any always-on host can serve the objects the build
cache and the verification artifacts keep, over HTTP with bearer tokens.

Options:
  -h, --help                  display help for command

Commands:
  serve [options]             Serve GET, HEAD and PUT under /o/<key> from a
                              directory
  state [options] [command]   Read and write small cross-run files kept in
                              the repository (refs/wf/state)
  help [command]              display help for command
```

</details>

#### `wf bucket serve`

Serve GET, HEAD and PUT under /o/<key> from a directory

Usage: `wf bucket serve [options]`

Examples:

```sh
wf bucket serve --dir ~/blobs --listen 127.0.0.1:8080 --read-token-file ~/.blob-read --write-token-file ~/.blob-write
```

<details><summary>Full help</summary>

```text
Usage: wf bucket serve [options]

Serve a directory as a blob store: GET, HEAD and PUT on /o/<key>. Meant for a
host that stays on (a laptop only when it is wired in as a store: a stable
address, a token, a network rule for the runners). It never lists a directory
and never deletes.

Auth: Authorization: Bearer <token>. GET and HEAD take the read token or the
write token, PUT takes the write token. A missing or wrong token is 401. The
tokens are read from files; they are never logged and never in a URL.

Answers:
  200  stored (PUT), or the object (GET, HEAD)
  400  a key that is empty, absolute, has a segment starting with a dot (so
       `..` too), or holds a character outside [A-Za-z0-9._-/]
  401  no token or the wrong one
  404  no such object (a prefix is never an object)
  405  any other method (DELETE included)
  412  PUT with If-None-Match: * on a key that already exists; the first
       writer wins
  413  an object over --max-object-mb

A PUT is written beside its key and moved into place, so a reader never sees a
half-written object. A PUT body is held in memory while it arrives.

Output: one JSON line on stdout when ready, {ok, listen, dir}; listen is the
address actually bound (use port 0 to pick a free one). The server then runs
until it is stopped. A failure prints {ok: false, error} and exits 1; a
malformed line exits 2.

Options:
  --dir <dir>                 the directory that holds the objects (created)
  --listen <addr>             host:port to bind, e.g. 127.0.0.1:8080
  --read-token-file <file>    file holding the read token
  --write-token-file <file>   file holding the write token
  --max-object-mb <n>         largest object accepted, in MB (default 1024)
  -h, --help                  display help for command
```

</details>

#### `wf bucket state`

Read and write small cross-run files kept in the repository (refs/wf/state)

Usage: `wf bucket state [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf bucket state [options] [command]

The state ref: small cross-run files (the EAS pointer, the run index) kept in
the repository as an orphan history under refs/wf/state of origin. A ref that
is neither a branch nor a tag starts no workflow when pushed. Run it inside a
checkout of the repository; the push needs the job's token to hold contents:
write (the eas-update job does).

Options:
  -h, --help                  display help for command

Commands:
  read <path>                 Print a file of the state ref
  write [options] <path>      Commit a file to the state ref and push it
  help [command]              display help for command
```

</details>

#### `wf bucket state read`

Print a file of the state ref

Usage: `wf bucket state read [options] <path>`

<details><summary>Full help</summary>

```text
Usage: wf bucket state read [options] <path>

Print the file at <path> of the tip of refs/wf/state on origin. Only the tip
commit and its trees are fetched, into a scratch repository (no history, no
other file, nothing written to the checkout); git then pulls just this one
file. A write keeps the ref to one commit (the tip it read, with its change), so
the ref holds one sealed database; a plain fetch of an older, longer history cost
minutes. Each git call is bounded by WF_STATE_READ_TIMEOUT_S (default 90).

Output: one JSON line, {ok, found, path, content}. A ref that does not exist
yet, or a path that is not in it, is {ok: true, found: false}: nothing was
stored, which is not an error. Any other failure (no network, no checkout)
prints {ok: false, error} and exits 1, so a caller never replaces a file it
could not read.

Options:
  -h, --help                  display help for command
```

</details>

#### `wf bucket state write`

Commit a file to the state ref and push it

Usage: `wf bucket state write [options] <path>`

<details><summary>Full help</summary>

```text
Usage: wf bucket state write [options] <path>

Commit a file to refs/wf/state and push it, creating the ref (an orphan
history) the first time. The body is read from --file, else stdin. The push is
fast-forward only: when another job moved the ref first, the tip is fetched and
the commit redone on it, up to 5 times, so no writer's files are lost.

Output: one JSON line, {ok, path, commit, ref}. A failure prints {ok: false,
error} and exits 1.

Options:
  --file <file>               read the body from this file instead of stdin
  --message <text>            the commit message (default: state: <path>)
  -h, --help                  display help for command
```

</details>

### `wf cache`

Shared storage for the results of targets and for compiler output

Usage: `wf cache [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf cache [options] [command]

Target results and compiler output come from the shared store or stay on this
machine. Hosted jobs use the first; ~/.config/wf/cache.json holds the choice, each
layer `local` or `blob`:
  {"targets":"blob","compiler":"blob"}

Layers (one prefix and one expiry each; `docs/solutions/ci/cache-layers.md`):
  targets    results and declared outputs of targets   14 days
  compiler   Rust compile output                       7 days

`wf ci run`, `wf run` and `wf check --staged` start loopback servers
that give the build engine and the compiler the shared store, each with a token of
this run, and stop them when the command exits (127.0.0.1 and localhost are added to
NO_PROXY, CARGO_INCREMENTAL is 0). Both use the store profile below. A required blob cache refuses
to start the command if its store cannot be used and fails the run if writes
are lost. The final cache.session.finished event carries compiler counts and
its requests separately from backing store activity. Keep CARGO_TARGET_DIR
stable between builds for compiler reuse.

Stores: the backend is a choice made in config, not in code. BUILD_CACHE_READ_STORES
and BUILD_CACHE_WRITE_STORES (the environment, then the vault) each hold a comma
list, and one entry names one store by its URL scheme:
  par+https://<link ending /o/>    an OCI pre-authenticated request; the link is the
                                   credential
  dav+https://host:port/o/         the bearer server of `wf bucket serve`
                                   (BLOB_DAV_READ_TOKEN, BLOB_DAV_WRITE_TOKEN)
  s3://bucket/prefix?endpoint=https://host&region=R&path_style=1&conditional=0&credential=r2|b2
                                   Cloudflare R2, Hetzner Object Storage, B2, AWS,
                                   MinIO, over SigV4 (BLOB_S3_READ_CREDENTIAL and
                                   BLOB_S3_WRITE_CREDENTIAL, each ACCESS_KEY_ID:SECRET_ACCESS_KEY).
                                   credential=r2 or credential=b2 gives that entry its own pair
                                   (BLOB_S3_{READ,WRITE}_CREDENTIAL_{R2,B2}), so one list can mix accounts
  azure://account/container/prefix an Azure Blob container, signed with the token of the signed-in
                                   `az` CLI (`azure/login` in CI); no key is stored
  file:///dir                      a directory on this machine
A credential is never part of a URL (one that is gets the entry refused) and never
printed. region defaults to auto; path_style=1 puts the bucket in the path instead
of the host name; plain http is accepted only for a loopback host.
With several entries each key has its own order of the stores, the same on every
machine: weighted rendezvous hashing of the key over the stores, each weighted by
what a GB of cache costs a month on its provider (clis/blob-cache/data/store-prices.json:
list prices with the free tier used first; R2, B2 and Azure are priced, any other
store gets the mean weight). A write goes to the first store of the key's order
(placement.writeCopies in that file, or WF_CACHE_WRITE_COPIES, for more copies), a
read asks the stores in the key's order and returns the first hit, and the
generation pointer is written to every store. WF_CACHE_USAGE, a file holding a
`wf ci cost` line, weighs the stores with each provider's use this month; every job
of a run must see the same file, or none. The write list names the same stores in
the same order as the read list, and it resolves only where a write is allowed (a
push to dev). A store that fails is passed over: the key's next store takes the
write, a read comes from the stores that answer, and a store that fails five calls
in a row is left out for the rest of the run (one stderr line says so).
Only when no store answers is it an error, and that error names the store. A list
of one store therefore fails as before. `wf ci preflight` probes each store and
fails only when none answers; with some down it warns and names them.
An entry written with a leading - (`-s3://b/p?endpoint=https://host`) is disabled,
which is the same as not declared: nothing contacts it. A list whose entries are
all disabled declares no store and fails commands that require blob caching. With
neither list set, BUILD_CACHE_READ_PAR_URL and BUILD_CACHE_WRITE_PAR_URL are read
as a one-entry par+https list, so nothing existing changes.

A run writes only when the tree is clean (untracked files count; under
`wf check --staged` what is staged does not), HEAD is an ancestor of origin/dev,
and node and pnpm are the versions mise.toml pins. Otherwise one stderr line
gives the reason (`dirty`, `not-on-dev`, `tools-unpinned`) and the run reads
only. The caps are in clis/blob-cache/data/budget.json.

Each cache layer ends with one `cache.session.finished` JSON record on stderr.
The record contains run/job context and the session outcome and duration. Its
`store` field contains:
  {"hits": n, "misses": n, "puts": n, "skipped": n, "quotaExceeded": n, "droppedPuts": n,
   "lastFailure": null | {"class": "unreachable" | "credential" | "rejected" | "quota-exceeded", "status": n | null},
   "requests": n, "bytes": n,
   "degraded": null | "unreachable" | "credential" | "budget",
   "latencyMs": {"get": T, "put": T, "exists": T},   T = {"n", "sumMs", "maxMs"}
   "stores": {"<name>": {"share", "calls", "hits", "puts", "failures", "bytesRead", "bytesWritten"}}}
hits and misses count reads, puts the entries written, skipped the calls that
sent nothing (cold, read-only, too large, or an entry already there), quotaExceeded
the writes the tenancy's full Object Storage refused (HTTP 400 StorageQuotaExceeded;
one extra stderr line `wf: build cache storage quota exceeded` flags it), requests
and bytes what the run spent against its cap, degraded why the run went cold.
latencyMs is how long the store took to answer the calls that went out: n of
them, their total and the slowest, in milliseconds (a put is the whole call,
with its existence check). droppedPuts counts the writes that were wanted and did
not land (a read-only run is not one: its refusal has its own event), lastFailure the
class and HTTP status of the last store call that failed, never the store's words.
stores is there only for a list of several: each store by a short name (provider and
bucket, never an endpoint), the share of keys it comes first for, and what this run
sent it.

Each operation also leaves one structured event on stderr (logfmt, source `ci-cache`):
`cache.write.refused` (warn: why the
run reads only, and for a dirty tree the paths), `cache.put.dropped` (warn),
`cache.shim.disabled` (warn: why the shared cache is off, also printed as a line),
`targets.summary` and `cache.event` (`wf cache event`: every restore and
save of a GitHub Actions cache layer, with its outcome and reason). The same steps send gauges to the
Better Stack source named by BETTERSTACK_METRICS_HOST and BETTERSTACK_METRICS_TOKEN
(labels as scope, name): ci.cache.requests{kind,result}, ci.cache.step_seconds{kind,verb},
ci.cache.degraded{kind,reason}, ci.cache.seeded{kind,checked|present},
ci.cache.store_requests{store,kind-call|hit|put|failure}, ci.cache.store_bytes{store,kind-read|written}, ci.targets.count{stage,outcome}, ci.targets.replay_ratio{stage},
ci.cache.events{layer,phase-outcome}, ci.cache.problems{layer,reason}
(`wf cache event`). Best effort: at most 6 seconds, never
a failed run; WF_CI_METRICS=off turns them off.

The verbs print one JSON object on stdout, documented under each verb; none
prints a PAR link. `status`, `gc` and `purge` are the operator's.

Options:
  -h, --help                  display help for command

Commands:
  compiler <command...>       Run a command with Rust compiles served from the
                              shared store
  status [options]            Bytes stored and requests this month against the
                              caps; exits 1 above either
  gc [options]                Delete cache objects: --evict-to <bytes>,
                              --prefix <p>, or --status
  purge <kind>                Start a new empty generation (every kind starts
                              over; the old entries expire by lifecycle)
  event <layer> <phase>       Record one restore or save of a CI cache layer in
                              CI_CACHE_EVENT; loud (an ::error annotation) when
                              it failed, never a failed job
  help [command]              display help for command
```

</details>

#### `wf cache event`

Record one restore or save of a CI cache layer in CI_CACHE_EVENT; loud when it failed, never a failed job

Usage: `wf cache event [options] <layer> <phase>`

Examples:

```sh
wf cache event pnpm restore --outcome error --key "$KEY" --reason "actions/cache/restore failed"
```

<details><summary>Full help</summary>

```text
Usage: wf cache event [options] <layer> <phase>

Record one restore or save of a cache layer in a CI job: a row of CI_CACHE_EVENT in
the job's database (the report job merges it into the sealed one), a `cache.event`
line on stderr, the gauges ci.cache.events{layer,phase-outcome} and, for a problem,
ci.cache.problems{layer,reason}. The cache actions call it right after
actions/cache, whose step is continue-on-error so that a failed restore never fails
the job: this is where the failure stops being silent. It exits 0 whatever it finds
(1 only for a command line it cannot read), and outside a CI job (no WF_CI_DB, no
RUNNER_TEMP) it records nothing.

Loud, not red: for outcome error or timeout it prints a workflow annotation on
stdout, before its JSON, and a red line in the job's step summary:

  ::error title=cache restore failed::layer=<layer> key=<key> reason=<text>
  ::error title=cache save failed::layer=<layer> key=<key> reason=<text>

Layers: targets, compiler, packages, bundler, browsers, references; a name with a stage after
the layer (`packages-flow-tests`) is that layer with that stage, any other name is the
layer `other`. The lineage columns come from the job (GITHUB_WORKFLOW, GITHUB_JOB,
GITHUB_RUN_ID, GITHUB_RUN_ATTEMPT) and --stage: a stage ending in `-<n>of<m>` is the
stage and its shard (`core-tests-1of3`).

Output: one JSON object {ok, recorded, layer, phase, outcome, reason, problem,
annotation, event: {run, attempt, workflow, job, stage, shard, layer, phase,
keyRequested, keyMatched, matchKind, sizeBytes, durationMs, outcome, reason}}.
problem is null, or restore-error, restore-timeout, save-error or save-timeout.

Arguments:
  layer       the cache layer, or layer-stage (packages, packages-flow-tests, ...)
  phase       restore or save

Options:
  --outcome <o>        ok, miss, timeout, error or skipped (required): from the
                       cache step's `outcome` (failure is error, cancelled is
                       timeout) and its cache-hit and cache-matched-key outputs
  --key <key>          the key asked for (a save: the key saved under)
  --matched-key <key>  the key the restore matched, empty for none
  --hit <true|false>   the restore's cache-hit output: an exact match
  --match-kind <k>     exact, restore-key or none (default: from --hit and --matched-key)
  --stage <name>       the stage, with its shard when it has one (core-tests-1of3)
  --shard <name>       the shard, when the stage name does not carry it
  --size-bytes <n>     the size of what was moved (default: measured over --path)
  --duration-ms <n>    how long the step took
  --started-ms <n>     when the step started (epoch ms): the duration is measured from it
  --reason <text>      what a failure, a timeout or a skipped save says for itself
  --path <p>...        the directories the layer moves, to measure their size
  -h, --help           display help for command
```

</details>

#### `wf cache compiler`

Run a command with Rust compiles served from the shared store

Usage: `wf cache compiler [options] <command...>`

Examples:

```sh
wf cache compiler -- cargo build -p wf-kit
```

<details><summary>Full help</summary>

```text
Usage: wf cache compiler [options] <command...>

Run a command with Rust compiles served from the shared store. A loopback server
starts in front of the store, the compiler cache starts behind a free port of this
run, and the command gets the environment that sends its compiles there. When the
command exits both stop. The command's exit code is this verb's. A store that cannot
be used, or a compiler cache that is not installed, fails the verb before the
command starts.

A hit costs one request, a miss one read and one write; the run is capped by
`requestsPerRun` and `bytesPerRun` of the `compiler` row in
clis/blob-cache/data/budget.json. Keep CARGO_TARGET_DIR the same between runs: a
compile's key includes it.

Output: the command's own, then one stderr JSON event `cache.session.finished` of
kind `compiler`. `compiler` has hits, misses and writeErrors. `webdav` has gets, puts
and failures. `store` has provider counters, latency and write verification.

Arguments:
  command     the command to run, after an optional --

Options:
  -h, --help  display help for command
```

</details>

#### `wf cache status`

Bytes stored and requests this month against the caps; exits 1 above either

Usage: `wf cache status [options]`

Examples:

```sh
wf cache status --json
```

<details><summary>Full help</summary>

```text
Usage: wf cache status [options]

What the build cache holds against its caps: the bytes stored in the Azure
container `clis/blob-cache/data/store-prices.json` names, against
clis/blob-cache/data/budget.json. Exits 1 above the cap. Needs the `az` CLI and
`az login`; nothing unattended depends on it.

Output: one JSON object on stdout, with or without --json: {ok, storedBytes,
storedBytesCap, objects, requestsThisMonth (null when the store reports none),
requestsPerMonthCap, layers, over: ["storedBytes" | "requestsPerMonth"]}. ok is false
when over is not empty. layers is one row per layer (targets, compiler, probe)
with {bytes, objects, ttlDays} from one object listing, or null when the listing
is unavailable. A failure (no az, no login, a call refused) prints
{ok: false, error} and exits 1.

Options:
  -h, --help  display help for command
```

</details>

#### `wf cache gc`

Delete cache objects: --evict-to <bytes>, --prefix <p>, or --status

Usage: `wf cache gc [options]`

Examples:

```sh
wf cache gc --evict-to 1500000000
```

<details><summary>Full help</summary>

```text
Usage: wf cache gc [options]

Delete cache objects. The bucket's lifecycle rules expire entries by age on
their own; this is for an overrun. Needs the operator's `az` login. Give
exactly one option. The generation pointer (meta/generation) is never deleted by
--evict-to, nor by a --prefix that does not start with meta/: losing it would
send every reader back to generation 0.

Output: one JSON object on stdout {ok, deleted, freedBytes, storedBytes}, the
bytes counted from the object listing; ok is false, with exit 1, when --evict-to
could not reach its target. With --status {ok, storedBytes, objects}, counted the
same way, and nothing is deleted. A failure (no login, a call refused)
prints {ok: false, error} and exits 1; a malformed line exits 2.

Options:
  --status            report what is stored and delete nothing
  --evict-to <bytes>  delete the oldest objects, by creation time, until the
                      bucket holds at most this many bytes
  --prefix <p>        delete every object whose name starts with <p> (not empty)
  -h, --help          display help for command
```

</details>

#### `wf cache purge`

Start a new, empty generation (every kind starts over; the old entries expire by lifecycle)

Usage: `wf cache purge [options] <kind>`

Examples:

```sh
wf cache purge targets
```

<details><summary>Full help</summary>

```text
Usage: wf cache purge [options] <kind>

Start a new, empty generation: every reader and writer moves to it at once, with
no list and no delete, and the old entries expire by the bucket's lifecycle. Use
it for a cached wrong result. The generation is one number in meta/generation, so
a purge starts every kind over; <kind> (targets or compiler) names what it is for and is
checked. Needs both planes of the build cache stores (BUILD_CACHE_READ_STORES to read the number and
BUILD_CACHE_WRITE_STORES to write the next one to every store, or the legacy
BUILD_CACHE_*_PAR_URL; the environment, then the vault). Unlike a run it does not ask for a clean tree on origin/dev: it writes no
task result, and a purge is how a wrong one is discarded.

Output: one JSON object on stdout {ok, kind, generation}. A failure prints
{ok: false, error} and exits 1; an unknown kind exits 2. No verb prints a link.

Arguments:
  kind        targets | compiler

Options:
  -h, --help  display help for command
```

</details>

## check

### `wf check`

Verify a change or the repository. One mode per run; the rest of the line goes to that mode.

Usage: `wf check [options]`

| Option | Meaning |
|---|---|
| `--staged` | the lefthook pre-commit gate: lint, simplicity budget, wf bundle freshness, affected typecheck and tests, cassette sets, secrets |
| `--budget` | the simplicity budget only |
| `--visual` | visual gate over changed routes: screenshots vs baselines, console errors, vision judges |
| `--drift` | fail when the generated agent config or the editor bundle is stale |

Examples:

```sh
wf check --budget
wf check --staged
```

<details><summary>Full help</summary>

```text
Usage: wf check [options]

Verify a change or the repository. One mode per run; the rest of the line goes to
that mode.

Options:
  --staged           the lefthook pre-commit gate: lint, simplicity budget, dead
                     references, cassette sets, secrets, and the targets a commit
                     waits for: lint and unit tests of the packages the staged
                     files are in, and the type check of whatever reads them. A staged file of a cassette
                     set, of `clis/mimic`, `tooling/mimic-drivers` or the Orca
                     pin runs `wf mimic verify --all` (`--live` too when the
                     reference's code or pin changed and its toolchain is
                     installed), and a staged file under a fixture tree (a
                     directory with a `fixture-provenance.json`) runs `wf
                     mimic verify --fixtures <dir>`. A target
                     with an earlier pass of the same inputs (this checkout's,
                     or one the shared build cache holds: `wf cache --help`)
                     replays, and the line `verify: <n> targets, <r> replayed`
                     says how many. The rest runs in CI, or by hand with
                     `wf run --changed`. The run writes to
                     the shared cache only when the tools match mise.toml, HEAD
                     is on origin/dev and nothing unstaged or untracked is in
                     the tree; otherwise it says why on stderr and reads only,
                     so a stale sandbox never seeds it
  --budget           the simplicity budget only; it also lints the workflows (actionlint)
  --workspace-crossings  JSON list of the path dependencies that cross a Cargo
                     workspace boundary; fails on one not in
                     clis/pipeline/data/workspace-crossings.json or an entry
                     that no longer crosses (the list only shrinks)
  --ts-packages      JSON list of the TypeScript packages outside frontend/;
                     fails on one not in clis/pipeline/data/ts-packages.json or
                     an entry with no package.json (the list only shrinks)
  --library-versions JSON report of every library's versioning: a Rust library
                     (libraries.json entry, or a crate under libraries/ or taken
                     by path from another workspace) must be registered, its
                     manifest version the latest in registry/index, released one
                     step at a time; a TypeScript library (frontend/libraries,
                     feature-kit, dbs) is private at 0.0.0 with workspace:*
                     siblings. Fails on a finding not in clis/pipeline/data/
                     library-versions-known.json or an entry that no longer
                     occurs (the list only shrinks); --write-known rewrites it.
                     Policy: docs/solutions/architecture/library-versioning.md
  --db-drift         JSON report of the dbs/<name> packages: the Zod schemas
                     under ts/src/schema must equal what bindings/*.ts generate
                     (one file per binding, bigint is z.number(), a stale,
                     missing or orphaned one fails); --write regenerates them;
                     --bindings also re-exports the bindings from the Rust types
                     (cargo test) and fails when bindings/ differs.
                     SQL that names a table of such a package fails anywhere
                     else but in a test
  --hook-launcher    JSON report of the git hooks that run the `wf` on PATH (a
                     stale release build) instead of ${CARGO_TARGET_DIR:-clis/
                     target}/debug/wf-lazy: a bare `wf` command or `command -v
                     wf` in a lefthook.yml job or an .lefthook script. Fails on
                     one not in clis/pipeline/data/hook-launcher-known.json
                     (each entry has a reason; the list only shrinks)
  --build-cache      JSON report ({ok, findings}) of what lets a Rust compile or
                     a target run without its cache: the repo-root
                     .cargo/config.toml must name the compiler cache as wrapper; a
                     tracked file must not override or remove the wrapper, skip
                     the results of targets, turn a target's cache off, carry a
                     compile-cache switch or an `off` cache driver; a CI job
                     that checks out installs it (setup-job does); a
                     Dockerfile stage runs cargo through the wrapper; a
                     workflow, an action or a git hook builds, tests and
                     checks only through wf run; a workflow or an action
                     sets up the Node, and package.json the package manager,
                     that mise.toml pins. Each
                     finding names file:line and the fix. Fails on one not in
                     clis/pipeline/data/build-cache-known.json (each entry has a
                     reason; the list only shrinks; --write-known rewrites it).
                     Docs, references/ and tests/ are not read
  --tool-names       JSON report of the build, test and CI tools that code names
  --complexity       JSON report of the Rust functions with more than 30 ways through them
                     outside their adapters. clis/pipeline/data/tools.json lists
                     each role, its tools' names and the files that may use
                     them; everything else says the role. Fails on any: there is
                     no exception list. Comments, docs, tests, .github/, .agents/
                     and infra/ are not read
  --waits            JSON report of arbitrary waits (a sleep, a timer promise or
                     a literal test timeout) outside the helpers in libraries/waits
                     (rust, ts, sh), in Rust, TS, Lua, shell and workflow YAML.
                     Fails on any: there is no allowance list
  --unbounded        JSON report of calls with no deadline (a reqwest client, a
                     cli_http request, a child process waited on, a fetch, a curl)
                     in Rust, TS and shell. Fails on one not in clis/pipeline/
                     data/unbounded-known.json (the list only shrinks;
                     --write-known rewrites it)
  --layout           every package's declared type (clis/pipeline/data/
                     package-types.json), placement, dependency edges and
                     generated-region drift, as JSON; --strict exits 1 on
                     any finding; --write regenerates the generated regions.
                     A pass proves shape and edges only: that each package is
                     listed, sits the way its type says and imports only what
                     its type allows. It says nothing about behaviour, naming
                     inside a ring or test coverage.
  --visual           visual gate over changed routes: screenshots vs baselines,
                     console errors, vision judges
  --drift            fail when the generated agent config or the editor bundle
                     is stale
  --dead-refs        fail when a doc, instruction, script or manifest names a
                     path, link, package, wf command, `wf browser|android` verb,
                     Lua device:<method> or pnpm script that no longer exists
                     (goals: their verbs and methods; with --staged: as the
                     index holds it, what a commit would record)
  --arch             fail when an architecture baseline or ast-grep ignores
                     list grew past `git merge-base HEAD origin/dev` or names a
                     wildcard path, or an ast-grep rule has no test with a
                     valid and an invalid case (also run by --staged)
  -h, --help         display help for command
```

</details>

### `wf check --build-cache`

Checks that Cargo uses the compiler cache, targets keep caching enabled, CI jobs install the compiler cache, and Docker build stages use it. Prints stable JSON with findings, file/line locations, and fixes; exits nonzero for an unrecorded violation. The explicit exceptions in `clis/pipeline/data/build-cache-known.json` may only shrink. Also runs in the local budget gate and CI root typecheck.

## ci

### `wf ci`

What a workflow decides and tells people about its own run: `wf ci plan` plans its jobs, `wf ci run` runs one of them, `wf ci comment` posts what failed in a red CI run on the pushed commit, `wf ci live` keeps the run's one pull request comment up to date, `wf ci tidy` frees the runner's disk, `wf ci preflight` checks first that everything the run needs is live, `wf ci cache-health` fails a run whose cache layers broke and `wf ci db` keeps the CI database.

Usage: `wf ci [options] [command]`

Examples:

```sh
wf ci
```

<details><summary>Full help</summary>

```text
Usage: wf ci [options] [command]

What a workflow decides and tells people about its own run: `wf ci plan` plans the jobs, deploy legs and capture jobs of a push, `wf ci run` runs one of those jobs, `wf ci comment` posts what
failed in a red CI run on the pushed commit, `wf ci live` keeps the run's one pull
request comment up to date, `wf ci prune` removes the comments of older heads, `wf ci tidy` frees the runner's disk, `wf ci preflight` checks first that
everything the run needs is live, `wf ci timings` and `wf ci progress` read what a run's jobs took, `wf ci resources` what their runners did meanwhile, `wf ci concurrency` how many runner slots are taken, `wf ci failed` names the step of the running job that went red, `wf ci cache-health` fails a run whose cache layers broke and `wf ci db`
keeps the CI database (test runs, usage of the commands, health reports, the ledger).

Options:
  -h, --help           display help for command

Commands:
  plan <what> [options] Plan a push: jobs, report, tests, legs, mimic.
  run [options]        Run the targets one job of the plan has.
  review <plan|ask|post>
                       What a model finds in the code a push added, as an
                       advisory review on the pull request.
  live [start]         Update the run's one comment on the pull request.
  prune [options]      Delete the CI comments of older heads from the pull
                       request.
  tidy [options]       Free the runner's disk when it is filling.
  preflight [options]  Check at the start that the cache, secrets, services and
                       runner are live and valid.
  timings [options]    What a run's jobs and steps took; --send makes them gauges.
  progress [options]   A running run: the jobs not done, their step and time.
  resources [options]  What each job's runner did (CPU, memory, I/O, pressure) and
                       what each target saw of it.
  concurrency [options]
                       Busy and queued runner slots of the account against the
                       cap of 20.
  graph [options] [workflow...]
                       The job graph of workflow files, reusable workflows
                       expanded and stage-gated jobs dropped.
  cost                 Blob billing, usage and explicit estimates,
                       with a separate conservative cache-placement snapshot.
  cache-health [options]
                       Fail the run when a cache layer degraded, lost or
                       refused a write.
  compile-timings <cargo-timing.html> --started-ms <ms>
                       The crates a cargo build compiled, one CI unit each, so
                       the report breaks the build step down.
  compiler-output <export-dir|bundle.js>
                       What Tamagui's compiler left in an iOS bundle: a report
                       for the run comment and the CI database.
  db <merge|record|query>
                       The CI database; its shared copy is a sealed SQLite file on the state ref.
  comment [options]    Comment on the pushed commit what failed in this CI run,
                       with the cause from each failed job's log.
  help [command]       display help for command
```

</details>

### `wf ci plan`

Plan the jobs, deploy legs and capture jobs of a push, and compare a run with its plan.

Usage: `wf ci plan <jobs|report|tests|mimic> [options]`

Examples:

```sh
wf ci plan jobs --sha "$GITHUB_SHA" --plan-file plan.json --step-outputs
wf ci plan report --plan plan.json --send
wf ci plan tests --changed
wf ci plan mimic --file - --step-outputs < message.txt
```

<details><summary>Full help</summary>

```text
Usage: wf ci plan <jobs|report|tests|mimic> [options]

Everything the pipeline decides before its jobs run, in one place; the setup job of
ci-compiled-graph.yml calls it. Each
subcommand prints one JSON object (exit 0) or {schema: "ci-plan/1", ok: false, error,
next} (exit 2 for a refusal); with --step-outputs it also appends the step outputs
its jobs read to $GITHUB_OUTPUT.

  jobs [--sha S] [--plan-file <file>] [--db-file <path>] [--step-outputs]
                         the jobs of one run: every target CI runs that has no earlier pass with the same inputs, priced by what it
                         took in earlier runs and packed into jobs of about five minutes. The plan names each target's hash, why it
                         runs and whether its time was measured; the targets that passed before are under `saved`. A cache store that
                         cannot answer is an error; one its spending stop switched off means everything runs. A commit with the
                         trailer `E2E-Fresh: browser|android|all` runs those tests although they passed. --step-outputs appends
                         <group>=true|false and <group>_matrix= for the groups tests, browser and android.
  report --plan <file> [--run <id>] [--db-file <path>] [--send]
                         the plan of a run against what its jobs did: each job's expected and actual seconds, and under
                         `hashedDifferently` the targets that read something in their job the plan did not see, so that their pass is
                         never found. --send emits the ci.shard.predicted_s and ci.shard.actual_s gauges.
  tests [<name>...] [--all | --changed [--base <ref>]] [--sha S] [--platform android|browser|ios] [--json]
                         the browser and device tests (e2e/*.lua), each with whether it is selected: by name, all, or those a change
                         since <ref> (default HEAD~1) reaches. Prints {sha, tests: [{name, script, platform, against, focus,
                         selected}]}.
  mimic [--message <text> | --file <path|-> | --sha <commit>] [--root <dir>] [--step-outputs]
                         the capture jobs of the marker in a commit message (default: HEAD), one per set; the
                         grammar and the checks are those of mimic-plan-core. A message without a marker plans
                         nothing ({go: false}).
                         Marker grammar (one marker per message, on a line of its own that begins with `[`;
                         prose that mentions it mid-line starts nothing):
                           [record <set>... [chunk=<minutes>] [fresh]]    record each set's reference on a hosted runner
                           [replay <set>... [rows=<prefix,...>]]          replay each set against its candidates, publish
                                                                          the diff; rows= limits it to the rows that start
                                                                          with a prefix and checks the known gaps of that slice
                           <set>      a cassette set: its directory name, or its path from the repository root;
                                      the directory holds a mimic.toml (a bare name that matches two is refused)
                           chunk=<n>  minutes per `wf mimic record --max-minutes` call, 1 to 60 (default 10)
                           fresh      drop the checkpoint of an earlier run: the record starts over
                         At most 8 sets. A malformed marker, an unknown set, a record of a set without a
                         [reference], a corpus and a [provision] block, or a replay of a set without a
                         cassette and a [candidate] fails with the rule it breaks (exit 2).
                         Prints {go, action: record|replay|null, chunk?, fresh?, rows?, sets: [names],
                         matrix: {include: [{name, dir, provision, drivers, node, python, go, rust, checkpoint,
                         candidates}]}, warnings, next}; --step-outputs appends go=, action=, chunk=, rows=,
                         fresh= and matrix=

Options:
  -h, --help           display help for command
```

</details>

### `wf ci review`

What a model finds in the code a push added, as an advisory review on the pull request.

Usage: `wf ci review plan|ask|post [options]`

Examples:

```sh
wf ci review plan --base origin/main
wf test backends up --only rca-service,rca-exec > .agents/tmp/backends.json
wf ci review ask --base origin/main --backends .agents/tmp/backends.json --out .agents/tmp/findings.json
wf ci review post --findings .agents/tmp/findings.json --dry-run
```

<details><summary>Full help</summary>

```text
Usage: wf ci review plan|ask|post [options]

A model reads the code a push added and judges it against the repo's qualitative
rules; what it finds becomes one advisory review on the branch's open pull
request, each finding on its line. Three steps, so that the model runs in a step
of the job that holds no credential:

  plan  names the commits: from the last finished run of the workflow (pushes a
        waiting run replaced are read too) to this one, and how many questions
        their code makes. Documents, lock files, fixtures and generated code are
        left out. Asks no model.
  ask   hands each question to the rca service `wf test backends up` started and
        writes the findings to --out. At most 6 questions of 40 KB, 3 at once; a
        larger push says how many were left out.
  post  posts the findings no earlier review holds, as one review. It never
        edits or deletes, and without a new finding it posts nothing.

Each prints one JSON line; exit 1 when it is not `ok`:
  plan  {ok, base, head, files, parts, partsDropped}
  ask   {ok, base, head, files, parts, partsDropped, errors, findings: [{path,
        line, rule, message, added, fingerprint}]}
  post  {ok, findings, posted, change, review}

Options:
  --base <commit>      plan, ask: review from here (plan's default: the last
                       finished run's commit, else the parent of the head)
  --head <commit>      plan, ask: review up to here (default: the job's commit,
                       else HEAD)
  --step-outputs       plan: set the step's outputs base and parts
  --backends <file>    ask: what `wf test backends up` printed
  --out <file>         ask: where the findings go
  --deadline <time>    ask: how long one question may take (default 8m)
  --findings <file>    post: the file `ask` wrote
  --dry-run            post: say what is new and post nothing
  -h, --help           display help for command
```

</details>

### `wf ci run`

Run the targets one job of the plan has.

Usage: `wf ci run --job <name> --plan <file> [--out <dir>]`

Examples:

```sh
wf ci plan jobs --plan-file .agents/tmp/plan.json
wf ci run --job "tests 3/12" --plan .agents/tmp/plan.json
```

<details><summary>Full help</summary>

```text
Usage: wf ci run --job <name> --plan <file> [--out <dir>]

Runs the targets one job of the plan has (`wf ci plan jobs --plan-file`). A target another
job passed meanwhile is replayed. What the targets print goes to stderr; the job's rows (each
target and each test that failed or was slow) go to its own part of the CI database, which the
report job merges. A test that failed and then passed in the same job fails the job: it is
flaky.

For a browser or device job, every recording lands under --out (default .agents/tmp/ci-run)
and summary.json there lists them.

Prints {ok, job, ran, replayed, failed: [targets], flaky: [tests], seconds, expectedSeconds};
exit 0 only when every target passed.

Options:
  --job <name>         the job's name in the plan, e.g. "tests 3/12"
  --plan <file>        the plan
  --out <dir>          where the recordings of a browser or device job go
  -h, --help           display help for command
```

</details>

### `wf ci tidy`

Free the runner's disk when it is filling.

Usage: `wf ci tidy [options]`

Examples:

```sh
wf ci tidy
wf ci tidy --dry-run
```

<details><summary>Full help</summary>

```text
Usage: wf ci tidy [options]

Frees the CI runner's disk before a run needs it. When the volume is over the
high-water mark it removes what can be built again, the cheapest to rebuild
first, until the volume is under the low-water mark:

  1. the build artifacts in a live target's `deps` directories that nothing has
     read or written for a week (the test binaries of every earlier version of
     the code; cargo never collects them)
  2. old `wf` installs under /opt/clis (the published one, `current`, and the
     newest three stay)
  3. whole cargo target directories nothing has built in for a week
  4. Rust incremental build state (the `incremental` directory of every cargo
     profile), last: the `wf` build's own keeps it at 30 seconds instead of 3
     minutes

Under the high mark it removes nothing. It never removes outside the two
directories it works in (the runner's work directory, three levels above the
checkout, and /opt/clis). Over the mark it prints what the volume holds, the biggest
directories under both, in the JSON and in the job summary, so a full disk can be
explained; under it nothing is measured (walking the runner's work volume cost
800 MB of reads and 20 s of I/O wait on every run), and the JSON carries a reason
instead of the biggest directories.

Output: one JSON line {ok, dryRun, usedPercent, highWater, lowWater,
freedBytes, afterPercent, removed: [{path, bytes, why, removed}], biggest:
[{path, bytes}]}.

Options:
  --root <dir>       the work directory to search for cargo output (default: the
                     runner's work directory)
  --installs <dir>   the directory of wf installs (default /opt/clis)
  --high <percent>   remove only at or above this use (default 70)
  --low <percent>    stop once use would be at or under this (default 60)
  --dry-run          say what would go and remove nothing
  -h, --help         display help for command
```

</details>

### `wf ci prune`

Delete the CI comments of older heads from the pull request.

Usage: `wf ci prune [options]`

Examples:

```sh
wf ci prune --pr 82 --dry-run
wf ci prune --pr 82
```

<details><summary>Full help</summary>

```text
Usage: wf ci prune [options]

Removes the CI comments of heads the pull request has moved past, so the pull
request carries only the latest head's comment of each workflow. A comment is
deleted only when it is the Actions bot's (github-actions[bot]), its first line
is exactly a CI marker, its run's head sha is known (GET actions/runs/<id>) and
differs from the pull request's head, and its workflow is the caller's or a
retired one (a flavor no ci-hosted*.yml label produces). A comment of another
current workflow is left for that workflow's own run; a comment whose run cannot
be resolved is kept. Human comments are never touched. `wf ci live` and
`wf ci comment` run the same pass after they write their own comment.

At most 25 comments are deleted per call (the output says "cap reached");
WF_CI_PRUNE=off disables the pass. A failure is reported in the output and never
fails the step: exit 0 always.

Environment: GITHUB_TOKEN (pull-requests: write), GITHUB_REPOSITORY;
optional GITHUB_REF_NAME (the branch whose pull request it is), GITHUB_RUN_ID
(the calling run, whose own comment is never deleted), GITHUB_WORKSPACE (where
.github/workflows is read for the current labels), GITHUB_API_URL.

Output: one JSON line {ok, dryRun, head, deleted: [{id, scope, flavor, run, sha,
why}], kept: [{id, why}], errors}.

Options:
  --pr <n>    the pull request (default: the open one of the branch)
  --dry-run   list what would be deleted and send no DELETE
  --commits   also prune the commit comments of the pull request's commits
  -h, --help  display help for command
```

</details>

### `wf ci live`

Update the run's one comment on the pull request.

Usage: `wf ci live [start] [options]`

Examples:

```sh
wf ci live start
wf ci live
```

<details><summary>Full help</summary>

```text
Usage: wf ci live [start] [options]

Brings up to date the one comment a CI run keeps on its pull request: the run's
report as it stands, the same text `wf ci comment` leaves when the run ends, with
the stats of every stage done (jobs with their state, time and the step a running
job is in, the minutes per job as a vertical bar chart, what the cache hit, the
slowest tests and steps, the VM's numbers). The logs of finished jobs are kept on
the runner for the run, so an update downloads each only once.

The comment is the last on the page: the CI comments of other runs are deleted,
this run's is edited in place and made when the run has none. Every job of the CI
calls it when it starts, the wf-build job first (`start` is the same, spelled for
that job), and the report job ends the run with `wf ci comment`.

With WF_CI_DASHBOARD_URL set the comment is a link to the CI dashboard, which
changes only when a run of a new commit starts or ends: then only `start` posts, and `wf ci live` without it makes no API call.

Nothing is posted when the branch has no open pull request. A failure to comment
is reported on stderr and never fails the step: exit 0 either way.

Environment: GITHUB_TOKEN (actions: read, pull-requests: write),
GITHUB_REPOSITORY, GITHUB_RUN_ID and GITHUB_SHA; optional GITHUB_API_URL,
GITHUB_SERVER_URL, GITHUB_REF_NAME (the branch whose pull request it is),
and WF_CI_LOG_CACHE (the directory finished jobs' logs are kept
in, default ~/.cache/wf/ci-logs).

Output: one JSON line {ok, posted, action?, commentId?, reason?}; action is
created or updated.

Options:
  -h, --help  display help for command
```

</details>

### `wf ci preflight`

Check at the start that the cache, secrets, services and runner are live and valid.

Usage: `wf ci preflight [options]`

Examples:

```sh
wf ci preflight
wf ci preflight --skip runner
```

<details><summary>Full help</summary>

```text
Usage: wf ci preflight [options]

The first job of a CI run: stops the run in seconds, with one verdict naming
what is wrong and what to do about it, when anything the run needs from start
to finish is not live and valid. Checks run in parallel:

  workspace       no file differs from the commit (the build cache refuses
                  writes from a dirty tree)
  toolchain       the node, pnpm and Rust versions mise.toml pins are the ones
                  installed (target hashes include them)
  env             GITHUB_TOKEN, GITHUB_REPOSITORY, GITHUB_RUN_ID, GITHUB_SHA
  secrets         every secret of the `ci` group (groups.json) is present and
                  usable (`wf secret verify --for ci`)
  build-cache     every declared store resolves, a probe object is written to
                  all of them and read back from each; an unreachable store
                  fails and names itself, no store declared passes
  ledger          the database answers and the ledger's tables exist (a
                  warning only: the budget skips its task checks without it)
  remote-chat-agent
                  /health answers (a warning only)
  ci-host         the token is valid and 200 API calls are left

Prints one JSON line {ok, failed: [names], checks: [{check, ok, required,
detail, next}]} and a table in the job summary; exit 1 when a required check
failed. A check that is not required is a warning.

Environment: GITHUB_TOKEN, GITHUB_REPOSITORY, GITHUB_RUN_ID and GITHUB_SHA;
optional GITHUB_API_URL, GITHUB_STEP_SUMMARY,
WF_PREFLIGHT_HEALTH (`name=url,name=url`, replaces the service checks) and
WF_BLOB_CACHE=off.

Options:
  --skip <names>  comma separated checks to leave out (workspace, toolchain,
                  env, secrets, build-cache, ledger, services, ci-host)
  -h, --help      display help for command
```

</details>

### `wf ci timings`

What a run's jobs and steps took; --send makes them gauges

Usage: `wf ci timings [--run <id>] [--send]`

Examples:

```sh
wf ci timings --run 44567666031
```

<details><summary>Full help</summary>

```text
Usage: wf ci timings [--run <id>] [--send]

What a run's jobs took, from the Actions API: for each finished job its duration, the time it waited for a
runner and its steps of 5 seconds or more; for each stage with several shards the spread (the slowest shard less
the fastest) and the slowest shard; the run's wall time; the run's profile (runner seconds, peak and average concurrent jobs, queue waits, critical path, parallel efficiency). Prints one JSON line {ok, run, sent, timings, profile}. The jobs (with queued_s and the runner), every step and the profile are kept as rows of CI_JOB, CI_STEP and CI_RUN. With
--send the same numbers go as gauges to the Better Stack source of the cache gauges (ci.job.duration_s,
ci.job.queue_s, ci.step.duration_s, ci.stage.spread_s, ci.run.wall_s, ci.run.runner_s, peak_jobs, avg_jobs, queue_s_total, queue_s_max, critical_path_s, parallel_efficiency), best effort: a refusing or missing source
costs a log line and never fails the run. In a CI run the run, repository and token are the run's own; elsewhere
pass --run <id> with GITHUB_TOKEN (or `gh` signed in) and GITHUB_REPOSITORY (or an origin remote on GitHub).

Options:
  --run <id>  the run to read (default GITHUB_RUN_ID)
  --send      also send the gauges
  -h, --help  display help for command
```

</details>

### `wf ci compile-timings`

The crates a cargo --timings build compiled, as one CI unit each

Usage: `wf ci compile-timings <cargo-timing.html> --started-ms <ms> [--stage wf-build] [--min-s 1]`

Examples:

```sh
"$dir/wf" ci compile-timings "$page" --started-ms "$started_ms"
```

<details><summary>Full help</summary>

```text
Usage: wf ci compile-timings <cargo-timing.html> --started-ms <ms> [--stage wf-build] [--min-s 1]

The crates a `cargo build --timings` compiled, as one CI_UNIT span each in the
job-local database, so the report breaks a long build step down by crate.
Every target of a crate (lib, build script, its run) is one span, from its
first start to its last end; a crate shorter than --min-s seconds is left out.

<cargo-timing.html> is cargo's page under <target-dir>/cargo-timings/.
--started-ms is the epoch milliseconds the build began (`date +%s%3N` just
before cargo). The row's job is WF_CI_JOB_NAME (else GITHUB_JOB), its stage
--stage (default wf-build). Without GITHUB_RUN_ID nothing is recorded.

Output: one JSON line {ok, stage, job, crates, recorded, slowest: [{crate, s}]};
exit 1 with {ok:false, error, next} when the page cannot be read.

Example:
  wf ci compile-timings "$CARGO_TARGET_DIR/cargo-timings/cargo-timing.html" --started-ms "$start"
```

</details>

### `wf ci progress`

A running run: the jobs not done, their step and time

Usage: `wf ci progress [--run <id>]`

Examples:

```sh
wf ci progress --run 44567666031
```

<details><summary>Full help</summary>

```text
Usage: wf ci progress [--run <id>]

A run that is going, in one call: how many jobs are done, running and not started, and for each job that is
not done the step it is in, its elapsed time, the time it has waited for a runner, and what the same job took in
the last green run of the branch. Prints one JSON line {ok, run, head, status, conclusion, progress}. The
Actions API shows no log of a running job, so the step is the finest grain; the per-unit rows of the test stages
(wf ci timings, the CI database) say more once a job ends.

Options:
  --run <id>  the run to read (default GITHUB_RUN_ID)
  -h, --help  display help for command
```

</details>

### `wf ci resources`

What each job's runner did and what each target saw of it

Usage: `wf ci resources [--stats <dir>] [--ledgers <dir>] [--run <id>] [--send]`

Examples:

```sh
wf ci resources --stats "$RUNNER_TEMP/runner-stats" --send
```

<details><summary>Full help</summary>

```text
Usage: wf ci resources [--stats <dir>] [--ledgers <dir>] [--run <id>] [--send]

What each job's runner did while it ran, from the sampler's stats-<job>.jsonl files (the report job downloads them to
WF_CI_RUNNER_STATS_DIR): one row per job in CI_JOB, in its sampler columns (cores, CPU average / p95 / max, I/O wait, memory and swap
peaks, load, PSI cpu / memory / io peaks, disk read and write MB, duration, idle_s with the CPU under 25%, saturated_s with
the CPU over 90% or CPU pressure over 20). The targets that ran in a job (the CI_TASK rows in the job's own database,
<--ledgers>/ci-db-<job>/rows.sqlite, default $RUNNER_TEMP/ci-db) are joined with the samples over their interval:
the same rows get, per task, seconds, its share of the stage's CPU seconds (CPU is reported per run, so it is split by
milliseconds), cores_used, how many tasks ran at once, and the CPU average and memory peak the job showed meanwhile. The
steps `wf ci timings` kept in the job-local database (CI_STEP of the run) are laid over the same samples (a sample covers
the seconds before its timestamp): CI_STEP holds, per step, duration_s, idle_s (CPU under 25%), saturated_s and
iowait_avg; a step no sample covers has no row, and a database with no CI_STEP yet gives none, so it runs after
`wf ci timings` has finished. A file's job is the API's (CI_JOB) name the file's first reading carries (WF_CI_JOB_NAME),
else the job that ran on the runner it names, else only the file's name; `joined` says which. Every reading is also a
CI_SAMPLE row. The rows go to the job-local database (`wf ci db merge` carries them on, each once).
Prints one JSON line {ok, run, sent, jobs, joined, tasks, steps, samples}. With --send the same numbers go as gauges (ci.job.cpu_avg, cpu_p95,
cpu_max, iowait_avg, mem_peak_mb, swap_peak_mb, psi_cpu_max, psi_mem_max, psi_io_max, idle_s, saturated_s; scope = job,
name = workflow; and ci.step.idle_s for each step over 30 s; scope = job, name = step), best effort.

Options:
  --stats <dir>    the directory of stats-<job>.jsonl files (default WF_CI_RUNNER_STATS_DIR)
  --ledgers <dir>  the directory of ci-db-<job>/rows.sqlite files (default $RUNNER_TEMP/ci-db)
  --run <id>       the run the rows belong to (default GITHUB_RUN_ID)
  --send           also send the gauges
  -h, --help       display help for command
```

</details>

### `wf ci concurrency`

Busy and queued runner slots of the account against the cap of 20

Usage: `wf ci concurrency [--phase start|end] [--run <id>]`

Examples:

```sh
wf ci concurrency --phase start
```

<details><summary>Full help</summary>

```text
Usage: wf ci concurrency [--phase start|end] [--run <id>]

How many of the account's runner slots are taken right now, from the Actions API: the jobs in progress (busy) and queued
of the repository's in-progress and queued runs, per workflow and in all (workflow `all`), against the cap of 20
concurrent jobs (WF_CI_RUNNER_CAP overrides it). One row per workflow in CI_CONCURRENCY (TS, RUN_ID, PHASE, WORKFLOW,
BUSY, QUEUED, RUNS_ACTIVE, CAP, HEADROOM; headroom is the account's, the cap less every busy job) in the job-local
database, and the gauges ci.runners.busy, ci.runners.queued and ci.runners.headroom (scope = workflow, name = phase).
Prints one JSON line {ok, run, phase, cap, busy, queued, runs_active, headroom, workflows}. Best effort: it always exits 0,
an unreadable API is {ok:false, error, next}. The repository and token are the run's own (GITHUB_REPOSITORY, GITHUB_TOKEN).

Options:
  --phase <start|end>  where in the run the reading is taken (default start)
  --run <id>           the run the row belongs to (default GITHUB_RUN_ID)
  -h, --help           display help for command
```

</details>

### `wf ci failed`

The step of the running job that went red, read live

Usage: `wf ci failed [--runner <name>] [--run <id>] [--notify]`

Examples:

```sh
wf ci failed --runner "GitHub Actions 7"
```

<details><summary>Full help</summary>

```text
Usage: wf ci failed [--runner <name>] [--run <id>] [--notify]

The step of the job you are in that went red, read live from the Actions API while the job (and the rest of its steps) still runs; a
job's log text is only published when it ends, its steps are not. The job is the running one on this runner (RUNNER_NAME). Prints one JSON line
{ok, run, job, url, failed_steps, annotations, task, logged, notified}. When a step is red it
  - sends the log line `ci.job.failed` (run, job, step, task, excerpt, sha, scrubbed, annotations) to the OTLP logs ingest (logged),
  - with --notify, posts the same fields as one JSON body to CI_FAILURE_HOOK_URL (environment, else the vault); without a URL that is a no-op (notified: null).
annotations is how many error annotations the API shows for the running job (null: unreadable). Exit 0 always: a report from inside a failing job
is never a second failure. WF_CI_LOGS=off skips the log line.

Options:
  --runner <name>  the runner whose running job to read (default RUNNER_NAME)
  --run <id>       the run (default GITHUB_RUN_ID)
  --notify         post to CI_FAILURE_HOOK_URL
  -h, --help       display help for command
```

</details>

### `wf ci cost`

Blob billing, measured usage and explicit estimates, with a separate conservative cache-placement snapshot.

Usage: `wf ci cost`

Examples:

```sh
wf ci cost
```

<details><summary>Full help</summary>

```text
Usage: wf ci cost [--publish <SECRET>]

Blob billing/usage evidence as one costs.v1.json line:
{ok, schemaVersion: 1, generatedAt, providers, placement}.

Each provider has scope, period, currency, collected timestamp and components
(compute/storage/egress for databases; storage/requests/egress for blobs).
Components distinguish actual billing, estimates and unavailable cost. Measured
usage has its own source timestamp. Missing amounts remain null. Snapshot-based
monthly run rates are not added to month-to-date costs or actual billed totals.

  azure     Cost Management ActualCost for the exact cache storage account;
            Monitor supplies storage, requests and egress independently.
            Needs az login; billing also needs Cost Management Reader.
  r2        Cloudflare GraphQL usage, priced from the shared versioned catalog.
            Needs CLOUDFLARE_COST_READ_TOKEN (Account Analytics Read).
            Storage is a monthly run-rate projection; bandwidth excludes small
            transfers. Contract rates and other storage classes may differ.
  b2        Live objects in the cache bucket, from BLOB_S3_READ_CREDENTIAL_B2.
            Snapshot excludes versions/multipart uploads and shared allowances.
            Account egress needs access to Backblaze usage reports.
            Interactive management credentials are not used in CI.

The placement object is a separate, legacy-compatible cache-usage snapshot.
It preserves observed usage and treats unmeasured free allowances as consumed;
assumedFields and basis identify assumptions, never billing observations.
Pin .placement as WF_CACHE_USAGE for the same provider weights in every job.

Partial or unavailable providers report their reasons without failing collection.
The exit code is 0 when a report is produced; usage errors return 2.

--publish also writes which providers reached their hard stop (billed
month-to-date spend at or over the cap in blob-cache's store-prices.json) to the
CACHE_BUDGET table of the shared CI database, and adds {budget: {published,
over}} to the line. A hosted run reads that table when it opens the build cache; when a provider in
its store list is over, the whole shared cache is off for the run (nothing moves to
the other providers); a list older than three days, or an unreachable database,
stops nothing. The CI Observatory workflow publishes it, because only it can read billing.
```

</details>

### `wf ci cache-health`

Fail the run when a cache layer degraded, lost or refused a write.

Usage: `wf ci cache-health [options]`

Examples:

```sh
wf ci cache-health
```

<details><summary>Full help</summary>

```text
Usage: wf ci cache-health [options]

Judge what the cache layers said about themselves in this CI run's job logs (the
`cache.session.finished` JSON records and the cache events) and exit 1 when one of
these happened, so the report job that runs it goes red:

  degraded          a layer went cold: the store was unreachable, its link
                    expired, or the run's request or byte budget ran out.
  rejected-write    a write the run needed was refused or dropped: the store
                    is full (StorageQuotaExceeded) or said no. An entry over its per-kind size cap is a deliberate
                    skip, not a refusal.
  seeded-lost       the run wrote N entries and the store holds fewer when asked
                    again ("seeded 7 of 10").

A disabled shared cache is a note, not a problem. The same verdict is the "Cache
health" section of `wf ci comment` and the live pull request comment. Reads the
run from the GitHub API (GITHUB_TOKEN, GITHUB_REPOSITORY, GITHUB_RUN_ID,
GITHUB_SHA; GITHUB_EVENT_NAME and GITHUB_REF_NAME say whether it is a push to
dev).

Prints one JSON object: {"ok", "events", "unreadable", "findings": [{"kind", "job", "detail"}],
"notes", "stages": [{"job", "stage", "replayed", "tasks"}]}. Exit 0 for a healthy
or incomplete report and 1 for a recorded problem. When GitHub job logs are
unavailable, the command reads published job ledgers in WF_CI_LEDGERS and
reports source "job-ledgers". A partial report without findings has "ok": null.
When neither source has evidence, "ok": null includes the reason.

Options:
  -h, --help  display help for command
```

</details>

### `wf ci compiler-output`

What Tamagui's compiler left in an iOS bundle exported without bytecode: a report, never a gate.

Usage: `wf ci compiler-output <export-dir|bundle.js> [--skin <name>]`

Examples:

```sh
pnpm exec expo export --platform ios --no-bytecode --output-dir "$RUNNER_TEMP/compiler-export"
wf ci compiler-output "$RUNNER_TEMP/compiler-export"
```

<details><summary>Full help</summary>

```text
Usage: wf ci compiler-output <export-dir|bundle.js> [--skin <name>] [--map <file.map>]

What Tamagui's compiler left in an iOS bundle exported without bytecode
(`expo export --platform ios --no-bytecode`): a report, never a gate.

Counted as call sites in the JavaScript:
  runtimeXStack, runtimeYStack   stacks the compiler could not flatten, which
                                 Tamagui still resolves on every render
  hoistedStyles                  styles of flattened elements, built once
  stableStyleViews               flattened views bound to the theme
  bundleBytes                    the size of the bundle

<export-dir> is searched for its largest .js file. --skin (default tamagui)
labels the build the bundle came from (EXPO_PUBLIC_SKIN).
--map (default <bundle>.map, from `expo export --dump-sourcemap`) names the source
files that still call a runtime stack, most first, as `leftovers`.

The counts also go to the job's log as one line (`compiler.output`), which the
run comment shows under the job, and to CI_METRIC as ci.compiler.output{skin,
measure} (the job-local database, merged by `wf ci db merge`).

Output: one JSON line {ok, skin, bundle, runtimeXStack, runtimeYStack,
hoistedStyles, stableStyleViews, bundleBytes, leftovers:[{file, stacks}]}; exit 1 with {ok:false, error,
next} when the path holds no bundle.

Example:
  wf ci compiler-output dist-compiler
```

</details>

### `wf ci db`

The CI database (its shared copy is a sealed SQLite file on the state ref): what CI used to send to HEALTH_RPT through ORDS.

Usage: `wf ci db <merge|record|traces|query|report|runs> [--db-file <path>] ...`

Examples:

```sh
wf ci db query "SELECT job, AVG(secs) FROM jobs GROUP BY job"
wf ci db merge "$RUNNER_TEMP"/ci-db/*/rows.sqlite
wf ci db runs --out pages-site/ci/runs --runs 50
wf ci db traces .agents/tmp/e2e-backends/traces.sqlite
```

<details><summary>Full help</summary>

```text
Usage: wf ci db <merge|record|traces|query|report|runs> [--db-file <path>] ...

The CI database: what CI used to send to HEALTH_RPT through ORDS (test runs,
usage of the commands, health reports, the ledger of tasks and jobs). The shared copy is one SQLite
file sealed with CI_DB_KEY on the state ref (refs/wf/state, ci/ci-db.sealed): every verb but `record` and `traces`
works on a private copy of it, and only `merge` (the report job) puts it back, with rows older than 14
days dropped.

  merge <rows.sqlite>...   fold the jobs' local databases into the working copy
                           and put the file back on the state ref (the report
                           job); a row already held is kept once
  record <table> <json>    add one JSON row to this job's local database
                           (WF_CI_DB, else $RUNNER_TEMP/wf-ci-db/rows.sqlite on
                           a hosted runner); tables TEST_RESULTS, WF_USAGE,
                           HEALTH_REPORTS
  traces <traces.sqlite>   count what the spans of this job say about its use cases (calls, failures, calls
                           out by kind, own time) and its screens (FCP, LCP), and add those rows to this
                           job's local database; the file is the one `wf test backends up --only traces` fills
  query <sql>              run one statement on the working copy and print its
                           rows as JSON
  report [--out <file>] [--baseline <file>]
                           emit the report document the app dashboards read (the newest 70 runs with their
                           jobs and every step, commands for the newest 10 runs, a per-step aggregate
                           with p50, p95 and the newer half of the runs against the older, and the cache
                           hit rate of each job; schema 2 in @db/ci-store); --out writes it to a file,
                           replaced atomically, and prints a summary (the Pages job publishes it as
                           ci/report.json for the app's CI tab); each step carries the units the shard runner ran inside it
                           (CI_UNIT, joined by WF_CI_JOB_NAME and the step's window) and the document lists
                           the long steps (p50 >= 2 min) with no breakdown (`uncovered`); --baseline <file>
                           (a JSON array of `job / step` keys) fails when one is not in it (`newUncovered`);
                           `tests` holds, per kind (flow, integration, e2e), the newest 12 test runs with
                           their counts and the jobs and steps they ran in, and at most 200 tests with
                           their time per run, failure, steps, and the slowest, failing, newly failing and
                           flaky lists
  runs --out <dir> [--runs N]
                           write the dashboard's run pages: index.json and one <run>.json for each of the
                           newest N runs (default 50): why each target ran, every job's time split into
                           waiting, queue, setup, build, tests and upload, the jobs that decided when the
                           run finished, the machines' CPU and memory, and what the caches answered
                           (`CiRunIndex` and `CiRunPage` in @db/ci-store)

Tables of `query` (plain SQL, read only; every column is a real one):
  runs                 one per CI run: its wall-clock time and parallelism
  jobs                 one per job: secs, queued_s, runner, cores, cpu_avg, mem_peak_mb, idle_s, saturated_s
  steps, commands      each step of a job, and each categorized command in it
  tasks                one per target that ran or was replayed: hash, outcome ran|hit, ms, passed, cores_used, concurrent
  units                one per unit a target runs: stage, unit, ms, outcome running|ran|hit|failed
  plans                one per planned run: the seconds of work aimed at per job, jobs at once, cache_off
  plan_jobs            the jobs the plan asked for: job_group, tools, seconds, install_s
  plan_targets         every target of the plan: hash, job, decision run|saved|elsewhere, why, changed (the files
                       that made it run again), seconds, measured; saved and elsewhere for the newest 50 runs
  tests, test_steps, test_totals
                       the slow or failed tests with failure and location, their steps, and each binary's counts
  cache_events         one per restore or save of a cache layer: outcome ok|miss|timeout|error|skipped, size_bytes
                       (`wf cache event --help`); cache_budgets holds the spending stop's months
  use_cases, screens   per job: each use case's calls, failures, calls out by kind and own time; each screen's
                       FCP and LCP samples
  metrics, runner_samples, concurrency_samples
                       every gauge received, the runners' samples, and the jobs busy at each moment
  harness_results, command_usage, reports
                       published test runs, wf commands with exit_code and duration_ms, health reports
docs/solutions/ci/parallelism-telemetry.md has recipes.

Options:
  --db-file <path>     use a plain SQLite file instead of the shared one (tests)

Output: one JSON object; `ok` false with `error` and `next` on a failure.
```

</details>

### `wf ci comment`

Comment on the pushed commit what failed in this CI run, so whoever watches the commit reads the cause without opening the run. It lists the run's jobs from the GitHub API and reports on every run, green or red: a header with links to the commit and the run and the runner, a Jobs table (result, time, runner, cache hits, misses and puts with mean and slowest get and put latency, Nx replays, docker layers cached, EAS export, upload and served seconds, the slowest step), the flow tests' crates (replayed or ran) and the e2e units of the commit (from the file WF_CI_RESULTS names). The report goes in the job summary and as a comment on the open pull request; a red run also gets a commit comment with a row per failed job and the cause from its log. A re-run of the same run on the same runner updates its comment, another run or runner gets its own and none is overwritten; a failure to comment never fails the CI: one stderr line gives the reason and the exit code stays 0. Output: one JSON line {ok, posted, commentId?, action?, prComment?, summary?, failedJobs, reason?}.

Usage: `wf ci comment [options]`

| Option | Meaning |
|---|---|
| `--dry-run` | print the comment as the body field of the JSON line (read it with `jq -r .body`) and post nothing |

Examples:

```sh
wf ci comment
wf ci comment --dry-run | jq -r .body
```

<details><summary>Full help</summary>

```text
Usage: wf ci comment [options]

Report on this CI run, most important first, so whoever watches the commit reads
the verdict and the cause without opening the run. It lists the run's jobs from
the GitHub API and reports on every run, green or red: a title (verdict, short
sha, branch, wall time) with links to the commit and the run; when a job failed,
a block per failed job (the step that failed, how long it took, a link, and the
log lines that say why) and one line naming the jobs skipped because of it; the
counts (passed, failed, skipped, build cache hit rate, docker layers cached);
"Where the time went" (wall time split into jobs running and waiting between them,
the longest jobs, runner waits from created to started, and the slowest steps,
tests, test suites and targets, read from the job logs' timestamps); a
Jobs table (result, job, time with a bar against the longest job, notes: cache
hit rate, replayed targets, docker layers cached, EAS export, upload and served
seconds, the slowest step); a Cache section (replayed targets,
compiler cache, package store restores and docker layers per job and for the run, and the tasks that ran for lack
of a hit, slowest first); the e2e units of the commit (from the file WF_CI_RESULTS
names, written by `wf test results --json`); and collapsed blocks with the slowest
steps per job, slowest tests, test suites, runs of the build engine (critical path, recoverable
time), deploy phases, the cache hits, misses, puts and latencies per job and the
flow tests' crates (replayed or ran).

For a hosted workflow a Trend section follows the job chart: this run's wall, critical path and queue against the median of the last 20 successful runs of the
same workflow in the shared CI database (WF_CI_DB_FILE names a SQLite file instead), the longest job of the critical path with its slowest step,
and line charts of the wall time of those runs. It is left out when the database cannot be read.

When the sampler's files cover the run's steps, "Where the idle time is" follows: the five steps with the most idle seconds (CPU under 25% of the samples over the
step) with their job, idle time, share of the run's idle and a category from a fixed list of step names (setup, install, cache, test wait, e2e boot, teardown, other),
and the overhead share (setup, install, runner start and stop, teardown over all step seconds) against the median of the same workflow's last 20 successful runs. "What
to do" then has one line for each signal that is amber or red, from one fixed table (clis/pipeline/src/infrastructure/ci_actions.rs): wall time against that median (10% / 25%
slower), overhead share (30% / 45%), idle share (35% / 55%), parallel efficiency (0.75 / 0.6, higher is better), queue wait in total (20 s / 60 s), a job's replay
against the median of those runs (10 / 30 points under), I/O wait average (10% / 20%) and sustained pressure (share of a job's seconds in 30 s stretches over 20% memory or I/O pressure, 2% / 10%); each line names the lever. A green signal has no
line. The blocks and lines that need the database or the step data are left out when it cannot be read or has none, and nothing else changes.

The report goes in the job summary ($GITHUB_STEP_SUMMARY) and as THE CI comment
of the pull request of the branch: the only one, last on the page, which is this
run's own (`wf ci live` keeps it up to date while the run executes, with the
stats of every stage so far; this is the final report); the CI comments of
earlier runs are deleted. When a job failed it also goes as a commit comment,
with a collapsed block per failed job holding up to 40 more log lines. The
charts are vertical bar charts, which a phone in portrait draws whole.

"What went wrong" is read from the job's log: the ##[error] lines, cargo test
lines ending FAILED and panicked at, the targets listed as failed, a flow or e2e
unit with a fail verdict and its bundle link, docker build lines starting with
#N ERROR, JSON {ok: false} errors and HTTP errors (`wf ship`'s returned HTTP 502
with its exitCode and stderr), and `wf: ...` errors; each line loses its
timestamp and colour and is cut at 300 characters.
Anything shaped like a token (ghp_, github_pat_), a bearer value or a
pre-authenticated URL (/p/<id>/n/ paths, signed query values) is redacted. The
comment stays under 60000 characters (GitHub caps one at 65536): the details are
cut first.

A re-run of the same run updates its comment in place, found by the marker line
<!-- ci-live run:<id> -->; the CI comments of other runs on the pull request are
deleted, and no comment of anyone else is touched. A failure
to comment never fails or masks the CI result: one stderr line gives the
reason and the exit code stays 0.

Environment: GITHUB_TOKEN (contents: write to comment, actions: read for the
jobs and their logs, pull-requests: write and issues: write for the pull
request comment), GITHUB_REPOSITORY, GITHUB_RUN_ID and GITHUB_SHA; optional
RUNNER_NAME (the marker and header), GITHUB_STEP_SUMMARY, WF_CI_RESULTS; optional
GITHUB_API_URL (default https://api.github.com), GITHUB_SERVER_URL (default
https://github.com) and GITHUB_REF_NAME (the branch in the header). The CI
workflow's report job sets them.

Output: one JSON line on stdout {ok, posted, commentId?, action?, prComment?,
summary?, failedJobs, reason?}: posted, action and commentId describe the commit
comment (only a red run makes one; action is created or updated), prComment is
{number, action, commentId} or {error} or null without an open pull request,
summary says whether the job summary was written, failedJobs the names of the
failed jobs (empty when the run is green); ok is false, with posted false
and the reason, when an environment variable is missing or the jobs, the comment
list or the post could not be reached (a log that cannot be read only says so in
that job's row). With --dry-run, {ok, posted: false, dryRun: true, failedJobs,
body}.

Options:
  --dry-run   print the comment as the body field of the JSON line (read it
              with `jq -r .body`) and post nothing
  -h, --help  display help for command
```

</details>

## content

### `wf content`

Generate the bundled offline Tamil course from the approved Anki deck.

Usage: `wf content import-tamil <deck.apkg> [--check]`

<details><summary>Full help</summary>

```text
Usage: wf content import-tamil <deck.apkg> [--check]

Generate the bundled offline Tamil course from the approved Anki deck.
Use --check to compare the checked-in curriculum and Tamil audio byte for byte.
Prints JSON with notes, topics, tamilAudio and audioBytes.
Requires Python 3.11 or newer.
```

</details>

## device commands

The device verbs of `wf browser` and `wf android`, Maestro's commands in kebab-case, generated from the command table (`clis/device-api/src/domain/device_api.rs`): `wf <noun> <verb> --help` prints one in full, `wf <noun> test --api` the Lua side (`--json` the table itself). Each prints one JSON line: `{ok, command, platform, device, ms, result}` and exit 0; a failure `{ok:false, error, evidence, verdict, met_after_ms, next}` and exit 1; a usage error exit 2; an Android lease conflict exit 3. The browser's own verbs (devices, hierarchy, check-taps, the debugger, the tailnet and the daemon) are under [browser](#browser), Android's (devices, hierarchy, lease, adb) under [android](#android).

| Verb | Maestro | Platforms | Result |
|---|---|---|---|
| `open-link` | openLink | both | {link} |
| `tap-on` | tapOn | both | {x, y, bounds} |
| `swipe` | swipe | both | {start, end, duration} |
| `scroll-until-visible` | scrollUntilVisible | both | {bounds, text, swipes} |
| `input-text` | inputText | both | {typed, ms} |
| `press-key` | pressKey | both | {key} |
| `back` | back | android only | {} |
| `extended-wait-until` | extendedWaitUntil | both | visible: the element {bounds, text}; not_visible: true; condition: its first truthy value; an optional miss: null (CLI: {met, value, ms, checks}) |
| `assert-visible` | assertVisible | both | the element {bounds, text}; an optional miss: null (CLI: {met, value, ms, checks}) |
| `assert-not-visible` | assertNotVisible | both | true; an optional miss: null (CLI: {met, value, ms, checks}) |
| `take-screenshot` | takeScreenshot | both | {path, width, height} |
| `assert-screenshot` | assertScreenshot | both | {path, verdict, match_percentage} |
| `start-recording` | startRecording | both | {path} |
| `stop-recording` | stopRecording | both | {files} |
| `get-element` | (ours) | both | {bounds: {left, top, right, bottom, cx, cy}, text} or null |
| `get-device-state` | (ours) | both | {screen: {width, height, dpr}, keyboard: {visible, bounds}, microphone: {input, consumed} \| null}, or the one part asked for |
| `get-pixel` | (ours) | both | {r, g, b} |
| `get-logs` | (ours) | both | ["<level>: <message> (at <frames>)", ...] |
| `clear-logs` | (ours) | both | {cleared} |
| `set-microphone-input` | (ours) | android only | {path, bytes} |
| `draw-strokes-on` | (ours) | both | {strokes, points} |
| `run-shell` | (ours) | android only | {stdout, exit_code} (Lua: stdout, exit_code) |

Lua only: `device:add_network_stub`, `device:get_network_stub_hits`, `device:get_debug_hits`.


## exec

### `wf exec`

The executor of an rca workspace (docs/solutions/architecture/rca-client-parts.md). It runs

Usage: `wf exec [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf exec [options] [command]

The executor of an rca workspace (docs/solutions/architecture/rca-client-parts.md). It runs
at the workspace, connects out to the rca service and performs every action a
model takes there: run a command, read, write, edit, list, search and cancel,
each confined to --root (docs/solutions/architecture/rca-executor-channel.md). The agent CLIs run
in the rca service; this is the only part that touches the workspace.

This is the separate binary rca-exec: `wf exec ...` runs `rca-exec exec ...` in
its place, found beside wf, else on PATH; `rca-exec serve ...` works too.

Every line on stdout is one JSON object and no verb prompts. A failure prints
{ok: false, error, next} and exits 1; a malformed line exits 2.

Options:
  -h, --help                  display help for command

Commands:
  serve [options]             Attach to rca and serve a workspace until the
                              channel closes
  status [--pid <pid>]        List running local executors
  stop [--pid <pid>]          Gracefully stop running local executors
  help [command]              display help for command
```

</details>

### `wf exec status`

```text
Usage: wf exec status [--pid <pid>]

Report local rca-exec processes owned by the current account. The JSON
includes whether a process is active, each PID, listening addresses when lsof
is available, and whether the known macOS launch agent is loaded.
Exit 0 for an empty or populated report.
```

### `wf exec stop`

```text
Usage: wf exec stop [--pid <pid>]

Request graceful shutdown of local rca-exec processes owned by the current
account and wait up to 15 seconds for exit. Unload the known macOS launch agent
when selected. Use --pid to stop one instance.
Exit 0 when the selected processes are gone, including if none were running.
Exit 1 if shutdown is incomplete.
```

### `wf exec serve`

Attach this directory to the rca service as an executor: open

Usage: `wf exec serve --rca-url <url> --workspace <id> --root <dir> [--executor <id>] [--worktree-base <dir>] [--browse-allow <dirs>] [--reconnect] [--reconnect-for <secs>] [--git-hooks] [--secret-env NAME] [--traffic-dir <dir>]`

<details><summary>Full help</summary>

```text
Usage: wf exec serve --rca-url <url> --workspace <id> --root <dir> [--executor <id>] [--worktree-base <dir>] [--browse-allow <dirs>] [--reconnect] [--reconnect-for <secs>] [--git-hooks] [--secret-env NAME] [--traffic-dir <dir>]

Attach this directory to the rca service as an executor: open
GET /exec/v2/executors?workspace=<id> (a WebSocket, Authorization: Bearer) and
run every request frame {id, tool, args} against --root, answering
{id, ok, result} or {id, ok: false, error: {code, message}}; run_command also
streams {id, stream, data} frames first, and worktree_setup streams its progress
as {id, seq, event} frames. A path outside --root and --worktree-base (a `..`,
or a symlink that leaves the directory it started in) is PATH_OUTSIDE_ROOT; only
browse reads elsewhere, inside --browse-allow. A second executor attached with
the same id replaces this one: rca closes this channel with code 4001. When the
channel ends, whatever still runs for it is killed.

Options:
  --rca-url <url>             The rca service, http://host:port or ws://host:port
  --workspace <id>            The executor's root workspace; a turn names it
  --root <dir>                The repository root every action is confined to
  --executor <id>             The executor's id (default: the workspace id); rca
                              keeps the workspaces made later (workspace.create,
                              worktree.create) with the executor that owns them
  --worktree-base <dir>       Where git_worktree_add makes worktrees, a directory
                              outside --root; confinement widens to it
  --browse-allow <dirs>       Comma-separated directories browse may list besides
                              --root and --worktree-base
  --reconnect                 When the channel drops (not a close with 4001), open
                              it again for the same executor: its ptys go on and
                              rca re-attaches to them by byte offset; the pause
                              doubles from 200 ms to 5 s
  --reconnect-for <secs>      How long --reconnect keeps trying (default 900); then
                              it prints {"event":"gave_up"} and exits 1
  --git-hooks                 Let the repository's own hooks run in the git actions
                              (commit, merge, rebase, checkout, ...); off by default
  --secret-env <NAME>         The environment variable holding the bearer (default
                              CHAT_AGENT_API_SECRET); the value is never printed
  --traffic-dir <dir>        New private directory for wf rca traffic --exec
  -h, --help                  display help for command

Environment only (no option):
  RCA_EXEC_ARTIFACT_ALLOW     Colon-separated directories whose files the artifact
                              actions (terminal-printed files) serve besides what
                              lies below the workspace; unset or empty, they serve
                              the workspace only. Each must exist.

Output, one JSON object per line: {ok: true, event: "attached", workspace,
executor, root, worktreeBase, rcaUrl} once the channel is open, then on a clean
close {ok: true, event: "closed", closeCode} and exit 0. A refused connection, an
unset bearer, a bad --root, --worktree-base or --browse-allow, a dropped socket
or a close with 4001 prints {ok: false, error, next} (with closeCode for 4001)
and exits 1. A missing option exits 2.
```

</details>

## fixtures

### `wf fixtures`

Supply device inputs independently of a driver. Set `WF_FIXTURES_DIR` to a private, dedicated directory.
Run `wf fixtures serve` in one terminal. The service binds to a random loopback port and writes
`service.json` with its address and owner token. A second service cannot use the same directory.
In another terminal with the same environment, select a unique `WF_FIXTURES_SESSION` per run.
This name selects local credentials. The HTTP session ID is random.

```sh
export WF_FIXTURES_SESSION=reader
wf fixtures create 600
wf fixtures launch
clip=$(wf fixtures speech "Why do we need a queue?" | jq -r .path)
wf fixtures upload microphone "$clip"
wf fixtures queue microphone first.m4a second.m4a
wf fixtures upload photos page1.png page2.jpg
wf fixtures clipboard "Include duplicates"
wf fixtures error camera denied
wf fixtures report
# After the app finishes
wf fixtures end
# Only when all sessions are done
wf fixtures shutdown
```

Speech uses macOS `say` or Linux `espeak` and FFmpeg. Supply a voice after the text.
`image` renders text with Swift/AppKit on macOS or a headless JDK 17 on Linux. `video` uses that PNG
and FFmpeg to make a two-second MP4. Each command returns a path, SHA-256, byte count and cache flag.
The host can reuse generated files across runs. Only explicit uploads are available to an app.
Uploaded bytes live in memory until consumed, replaced, ended or expired. Ending returns the report
and removes the client files. Shutdown removes the service credentials. Preserve reports before expiry.
Keep this directory private. Never publish credentials, launch files or clipboard contents.

Run Lua with `wf fixtures lua path.lua` or use the same namespace in a device test.
Uploads return unique occurrence IDs. A queue returns IDs in delivery order.

On the iOS simulator, start Metro with both `EXPO_PUBLIC_DEVICE_LAB=1` and
`EXPO_PUBLIC_DEVICE_INPUTS=1`. Open the app once to warm a cold Metro build before minting a
60-second invitation. For a manually operated app, use the loopback port from the private launch
file and append `?wfInput=<port>.<session>.<code>` to the launch URL. Keep that URL private.
On web, enable the same two public flags for `wf test prepare --web --force` and serve the export
locally. Use `wf browser start-device --device reader --screen-size iphone-15-pro --orientation landscape`
and `wf browser test <file> --device reader --reuse-device` for multiple stages in the same tab.
Omit reuse for an isolated test. Browser microphone state is null. Use the occurrence returned by
the fixture service for consumption, cancellation and completion.

In either test, generate the invitation immediately before opening the app.

```lua
device:open_link(fixtures:launch(env.APP_URL), {relaunch=true})
assert(fixtures:wait_until_paired(55000))
```

The wait checks redemption of the latest invitation. Pairing for device inputs grants no RCA
access. Use the normal connection controls to pair with RCA. A launch without an invitation
leaves the normal device adapters in place. A failed pairing blocks capture until relaunch.
Once paired, missing inputs are errors. To return to device inputs, relaunch without a code.

```lua
local clip = fixtures:speech("Why do we need a queue?")
local id = fixtures:upload("microphone", {path=clip, speed=2})
local page = fixtures:image("First page")
fixtures:upload("photos", {paths={page, "second.png"}})
fixtures:queue("clipboard", {{text="revise"}, {error="empty", delayMs=250}})
-- Start recording in the app before waiting.
fixtures:wait(id, "consumed", 3000)
fixtures:wait(id, "finished", 10000)
fixtures:assert_queue_empty("microphone")
assert(#fixtures:report().pending == 3)
```

`wait_until_consumed(source, ms)` and `wait_until_finished(source, ms)` follow occurrences queued
by the script. Prefer `wait(id, event, ms)` for interleaved operations. The default is ten seconds.
`wf fixtures wait <id> <event> <ms>` reads the same history, including events that already happened.

#### HTTP contract

POST JSON to the local address from `service.json` with `Authorization: Bearer <credential>`.
Include `session` in the body except for owner operations. Success returns HTTP 200 and `ok: true`.
Errors return `ok: false` and `error` with HTTP 400 for invalid input, 401 for invalid access,
409 for a missing input or 413 for a request over 32 MiB.

| Path | Credential | Request and result |
|---|---|---|
| `/v1/sessions` | Owner | Optional `ttlSeconds` from 1 to 86400, default 3600. Returns session, control token and expiresAt. |
| `/v1/code` | Control | Issue a single-use code for 60 seconds. `launch` writes it to a private file with url and session. |
| `/v1/pair` | Code | Return an app token, invalidating the previous app token. Independent of RCA. |
| `/v1/inputs` | Control | Supply a batch. Return items with id, source, ordered hashes and queuedAt. |
| `/v1/take` | App | Supply source. Consume and return the next item and its input. |
| `/v1/finish` | App | Supply id and outcome (finished, failed or cancelled). Repeating the same receipt is safe. |
| `/v1/report` | Control | Read paired, pending and history. Each history entry includes consumedAt, outcome, error and endedAt. Times are Unix milliseconds. |
| `/v1/end` | Control | Return a final report and erase this session. |
| `/v1/shutdown` | Owner | End all sessions and stop the process. |

For example, append two microphone inputs with this request, replacing the placeholders locally.

```json
{"session":"<session>","batch":{"source":"microphone","replace":false,"items":[
  {"files":[{"mime":"audio/mp4","data":"<base64>"}],"speed":1,"delayMs":0},
  {"error":"unavailable"}
]}}
```

Set `replace` to true to replace pending inputs for this source only. A batch contains 1–128 items.
Pending media and text total at most 128 MiB per session. Use one file per input except for an ordered
`photos` selection. Use MP4 audio, WAV, MPEG or WebM audio for `microphone`, MP4 or WebM video for
`video`, PNG, JPEG or WebP for `camera`, `photos`, `clipboard` or `screenshot`. A clipboard input
can also contain only `text`. Supply `error` alone to simulate denied, unavailable, cancelled, empty or
corrupt input. Optional delayMs is 0–120000 and speed is 0.1–64. The app applies these at capture.
The screenshot file is for the desktop sender. The reader's shortcut hint takes no input.

## flow

### `wf flow`

The flow harness: vitest over the app's *.flow.test.tsx (harness doubles, jsdom), the third runner beside `wf browser test` and `wf android test`.

Usage: `wf flow <run|goldens> [options]`

Examples:

```sh
wf flow run
wf flow goldens --snapshots .flow-goldens/light/snapshots --goldens tests/goldens --color-scheme light
```

<details><summary>Full help</summary>

```text
Usage: wf flow <run|goldens> [options]

The flow harness: vitest over the app's *.flow.test.tsx (harness doubles, jsdom), the third runner beside
`wf browser test` and `wf android test`.

  run [<test file>]   run the flow tests (all, or one file) and write .flow-report/{report.json,index.html,debug.jsonl};
                      --publish uploads the run as a bundle; --json prints {verdict, exitCode, tests, failed, files,
                      durationMs, report, debug}
  goldens             paint the frozen pages a flow run wrote and compare them with the goldens (`wf flow goldens --help`)
```

</details>

### `wf flow run`

Runs the flow tests of frontend/<app> (vitest, vitest.flow.config.ts, --configLoader runner), all of them or one file, with FLOW_DEBUG_OUT pointed at .flow-report/debug.jsonl so the tests' logAt/breakAt stops are recorded. Flow tests are TypeScript: there is no --script here; a logpoint or breakpoint is a line in the test (`logAt(file, line, [exprs])`, `breakAt(...)` from @lib/flow-test-harness). Ends with "report: <.flow-report/index.html>"; --publish uploads the report dir as a run bundle (`wf test publish`) and posts its test_runs row. Exit code is vitest's.

Usage: `wf flow run [<test file>] [--file <test file>] [--app mla-tamagui] [--goldens | --update-goldens]`

Examples:

```sh
wf flow run --update-goldens
wf flow run --goldens
```

<details><summary>Full help</summary>

```text
Usage: wf flow run [<test file>] [--file <test file>] [--app mla-tamagui] [--goldens | --update-goldens]
                   [--theme light|dark|both] [--publish] [--json]

Runs the flow tests of frontend/<app> (vitest, vitest.flow.config.ts, --configLoader runner), all of them or one file,
with FLOW_DEBUG_OUT pointed at .flow-report/debug.jsonl so the tests' logAt/breakAt stops are recorded. Flow tests are
TypeScript: there is no --script here; a logpoint or breakpoint is a line in the test (`logAt(file, line, [exprs])`,
`breakAt(...)` from @lib/flow-test-harness). Ends with "report: <.flow-report/index.html>"; --publish uploads the report
dir as a run bundle (`wf test publish`) and posts its test_runs row. Exit code is vitest's.

Screenshots and goldens, as in Flutter's golden tests: every test's last screen, and every screenshot(name) /
session.screenshot(name) it takes, is frozen as HTML and painted by Chromium after vitest (`wf flow goldens`, phone
size), so the report shows each one. Without a flag nothing is compared and only the light theme is painted. --goldens
compares every screenshot with tests/goldens/<suite>/<name>.<theme>.png and exits 1 on a difference or a missing golden;
--update-goldens writes them. --theme light|dark|both (default: light, or both with a goldens flag). With one test file
only that file's goldens are touched; a full --update-goldens run also removes goldens no test produces any more. Each
theme ends with "goldens (<theme>): <.flow-goldens/<theme>/report.html>".
```

</details>

### `wf flow goldens`

The flow harness's golden pass, with no device (`wf flow run` calls it after vitest): renders each <snapshots>/<suite>/<name>.html (the frozen DOM a flow test wrote) in headless Chromium, offline, keeps the top --max-height px of the page, downscales it to --max-width and compares it with <goldens>/<suite>/<name>.<scheme>.png (pixelmatch at --pixel-threshold, default 0.1; a match differs in at most --threshold of the pixels, default 0.002). A mismatch writes actual, expected and diff PNGs under <report dir>/out/; every golden gets a sidecar .json. --update rewrites the goldens and removes those no snapshot produced (not with --keep-unused); --save only paints each screenshot to <report dir>/out/<suite>/<name>.<scheme>.actual.png and compares nothing. The report is a gallery page.

Usage: `wf flow goldens --snapshots <dir> --goldens <dir> [--color-scheme light|dark] [--report <file>] [--threshold <ratio>]`

Examples:

```sh
wf flow goldens --snapshots .flow-goldens/light/snapshots --goldens tests/goldens --color-scheme light --threshold 0.0001 --report .flow-goldens/light/report.html
```

<details><summary>Full help</summary>

```text
Usage: wf flow goldens --snapshots <dir> --goldens <dir> [--color-scheme light|dark] [--report <file>] [--threshold <ratio>]
                       [--pixel-threshold <0..1>] [--width 393] [--height 852] [--max-width 360] [--max-height 2*height]
                       [--update | --save] [--keep-unused]

The flow harness's golden pass, with no device (`wf flow run` calls it after vitest): renders each
<snapshots>/<suite>/<name>.html (the frozen DOM a flow test wrote) in headless Chromium, offline, keeps the top
--max-height px of the page, downscales it to --max-width and compares it with <goldens>/<suite>/<name>.<scheme>.png
(pixelmatch at --pixel-threshold, default 0.1; a match differs in at most --threshold of the pixels, default 0.002).
A mismatch writes actual, expected and diff PNGs under <report dir>/out/; every golden gets a sidecar .json.
--update rewrites the goldens and removes those no snapshot produced (not with --keep-unused); --save only paints
each screenshot to <report dir>/out/<suite>/<name>.<scheme>.actual.png and compares nothing. The report is a gallery page.

Output: {"ok","scheme","report","counts":{match,updated,mismatch,missing,errors},"unused":[..],"errors":[..],
"goldens":[{"name","verdict","ok","message","golden","actual","expected","diff","differing_pixels","ratio"}],"next"}
```

</details>

## ui

### `wf ui`

```text
Usage: wf ui chart|crawl|fuzz [<verb>] [options]
       wf ui check-code

The app's screens: what the source says they are, which of them a walk
reaches, and how they take input. Each verb prints one JSON object.

  chart                  List the app's screens from the source, ranked, with
                         the way to each; map its controls and plan navigation
                         checks. No device.
  crawl                  Walk a resettable fixture through a platform harness
                         and keep every screen and action it reached. Also the
                         dataset of those walks and the fixtures to walk.
  fuzz                   Single actions, recorded paths, goals and a goal queue
                         on a fixture, with or without the text planner.
  check-code             Check this command's own code: TypeScript types, Python
                         annotations and types, and the layer boundaries of
                         every Python package under clis/.

`wf ui <group> --help` has the details of each.
```

### `wf ui chart`

```text
Usage: wf ui chart [--root DIRECTORY] [--app DIRECTORY] [--out FILE] [--states N] [--exclude FILE]
       wf ui chart map [--root DIRECTORY] [--app DIRECTORY] [--out FILE] [--rank-against SQLITE [--changed FILE]]
       wf ui chart contracts --map FILE [--out FILE] [--rank-against SQLITE [--task-route PATH] [--changed FILE] [--limit N]]
       wf ui chart contracts --map FILE --verify ID --reset URL [--device NAME] [--screenshots DIRECTORY]
                              [--record-to SQLITE --crawl-id ID] [--out FILE]

What the app's source says about its screens, without opening a device.

Alone it lists the app's screens, as ui-screens/1. A screen is a route in one
of its states: its base view, or a branch the code picks on a condition
(loading, empty, error, success, selection, overlay). Each has an id made of
the route, the component and the condition, so moved lines do not change it,
and the fewest actions that lead to it from the route's own URL. `path` is
null when only data, a failure or a scenario brings the state up. `landmarks`
are the elements that show in no other state of the same route.
`opening` is how to bring the screen up: a scenario, an address and taps. It
comes from the scenarios in the features' testing/scenarios.ts, each a set of
port doubles with the screens it provides, or from `path` in the scenario
`ready`. It is null when neither reaches the screen; noFixture then says why,
and the count of these is the list of scenarios still to write. A scenario that
provides a screen the app does not have fails the command.
`links` are the ways between the listed screens: the control to press and its
handler (`onBack` is a way back), or the scenario that brings the screen up.
Base views rank first, then the other states by how many actions lead to them
and on how many other routes they show. A state is listed once, on the first
of its routes; an error component counts once whatever the error.
--states N keeps the N highest-ranked states beside the base views.
--exclude names the routes and components to leave out, each with its reason
(default clis/ui/analysis/excluded-screens.json); the list repeats them.

Map reads Expo routes, layouts, and controls without opening a
device. It reports source locations, stable candidate IDs, conditions, and
a graph of route and state nodes linked by actions. A null destination marks
an effect the source analysis could not resolve.

Contracts plans the navigation checks the source implies, from a saved map.
--verify replays one runnable check in a browser and --record-to saves the
result in a crawl database.
```

### `wf ui crawl`

```text
Usage: wf ui crawl --platform browser|ios|android --fixture NAME --catalog FILE --build ID --store DIRECTORY [--max-actions N] [--traversal bfs|dfs|ranked] [--ranked-map FILE] [--from-build ID | --replay-to FINGERPRINT | --recover-to FINGERPRINT] [--journey NAME] [--database PATH] [--recover]
       wf ui crawl --targets LIST --platform browser|ios|android --fixture NAME --catalog FILE --build ID --store DIRECTORY
       wf ui crawl dataset import --database PATH --store DIRECTORY [--store DIRECTORY ...] [--runs-only]
       wf ui crawl dataset journey --database PATH --platform browser|ios|android --fixture NAME --build ID --journey NAME
       wf ui crawl dataset detached --database PATH --platform browser|ios|android --fixture NAME --build ID [--limit N]
       wf ui crawl dataset archive --out screenshots.tar --store DIRECTORY [--store DIRECTORY ...]
       wf ui crawl dataset compact-archive --database PATH --out screenshots.tar --archive FILE [--archive FILE ...] [--include-linked]
       wf ui crawl dataset stage --directory DIRECTORY --revision SHA
       wf ui crawl dataset link-artifact --database PATH --repo OWNER/REPO --artifact ID [--run RUN_ID]
       wf ui crawl dataset screenshot --database PATH --platform browser|ios|android --fixture NAME --build ID --fingerprint FINGERPRINT --out PATH
       wf ui crawl dataset compare --database PATH --platform browser|ios|android --fixture NAME --from-build ID --build ID --journey NAME
       wf ui crawl dataset replay-links --database PATH --map FILE --out FILE [--replay ID]
       wf ui crawl dataset observed-links --database PATH --map FILE --directory DIRECTORY
       wf ui crawl fixture build --skin tamagui|orca|rn|shadcn --platform browser|ios --out DIRECTORY
       wf ui crawl fixture serve --out DIRECTORY [--export DIRECTORY] [--port N]

Crawl starts from a resettable fixture. Breadth-first traversal is the default.
Use --traversal dfs to follow a verified branch before trying its siblings.
Use --traversal ranked to minimize the verified restore path while favoring
preferActionPrefixes. Ranked compares each unmatched action as if it required
two extra restore steps. It uses the same exact restore rules as DFS.
All orders can resume the same graph and retain screen and action evidence. The
catalog contains fixtures with an id, a reset URL, and safe actions.

--targets visits exactly the screens of a list `wf ui chart --out` wrote, in
its order, and explores nothing. Each is opened as its `opening` says: the
fixture's reset URL plus the address, with ?scenario= naming the scenario, then
the taps. An element below the fold is scrolled to once. arriveMs in the
fixture is how long a screen may take (default 10000).
A screen counts as reached when the app's route and scenario markers agree and
one of the landmarks the list names for it shows; without landmarks its actions
have to change the screen. The captures and report.json go to
targets/<platform>-<build>/ in the store: for each screen its screenshot and
elements, in the browser also the layers it is drawn from (`wf browser layers
--screen`), toldBy or the reason it was not reached, sameAs when it looks like an
earlier one, and durationMs. The output is the counts and what was not reached;
a screen without an opening is not visited and counts as noFixture.
The app needs its scenarios: `fixture build` exports it with them in one skin,
and `fixture serve --export` serves that export for the fixture app-scenarios.
An iOS export is served as the update Expo Go opens, so a visit needs no Metro:
give --platform ios, --device and --ios-driver appium. {visit} in a reset URL is
new each time, which makes the phone load the app afresh as a browser does.
Expo Go keeps much of each load in memory, so it is restarted every 15 screens.

Configured Better Stack OTLP credentials enable telemetry for crawls and
queued goals. Set WF_UI_TELEMETRY=off to disable it. The crawl result
or queue telemetry event reports the run ID, trace ID and ingest status.
Loopback browser crawls forward static app events to Mobile Learning App
when its ingest credentials are configured. Console text and event fields
stay local. The crawl receipt reports how many events were sent and pending.
For direct app forwarding, prepare the web export with
WF_UI_TELEMETRY=betterstack wf test prepare --web and set
WF_UI_APP_LOGS=direct for the crawl to use only the app's transport.

Supply preferActionPrefixes to order a fixture's DFS choices by selector prefix.
Other eligible actions still run when DFS reaches their branches. Supply
tap-on actions with strategy id or text and an exact selector. Use input-text
with a selector and a synthetic text value. Set whenEmpty to true for fields
that should receive a value only while empty. The optional discover list names
safe test-ID prefixes for automatic tap discovery. Generated IDs use a unique
stable label when available. Gestures are back, dismiss, and
scroll. Browser fixtures can opt into discoverVisible to discover named,
uniquely selectable controls in the viewport. excludeLabels lists exact
labels to skip during visible-control discovery. discoverBrowserIds adds
full-match test-ID patterns for known clickable browser rows that have no
accessibility role. Use an isolated fixture
with resettable data and mocked side effects for broad discovery.
Back uses system Back on Android and a visible Back control on
browser and iOS. Scroll takes from and to viewport coordinate pairs. Browser
catalogs also accept swipe actions with an exact id or text selector and an
optional duration in milliseconds. Use to for two viewport percentages
(1–99), or toId for the exact test ID of a visible destination element.
The browser resolves both element centers at execution time for toId.
A browser tap or id swipe can use within with a containing test ID to
target a repeated label or drag handle inside a specific panel or row.
The swipe starts at the current center of the visible target, so the same
recipe can drag a relocated mascot or swipe a sheet from its handle. The crawl
supports draw-strokes-on for browser and Android with an exact id or text
selector and source guide or template. An optional whenText limits drawing
to one matching visible prompt or a list of prompts that must all be visible.
The crawl resumes from the graph for the supplied build and fixture, and reports
blocked and pending actions. --from-build compares against an earlier graph.
A fixture can specify resetActions with tap-on and assert-visible steps using
exact id or text selectors. The steps run after opening the reset URL and before
sampling the root fingerprint. They are repeated on replay and restore.
--replay-to verifies the shortest saved path to the specified fingerprint.
--recover-to takes a destination from dataset detached. It restores the archived
edge only after the rooted witness reaches the exact same fingerprints on two
fresh resets. A failed recovery keeps the existing crawl edges.
DFS continues directly when the live checkpoint matches the selected
branch. When it backtracks, it can reuse a shorter verified path from the
live screen. If that path fails a checkpoint, it resets the fixture and
restores the shortest verified route from the root.
For browser fixtures with a fuzzer-fixture-route marker, a replay can match
the same saved hierarchy despite changes to discovery. After a scroll it
can also match one clipped duplicate DOM row at each viewport edge. The
route, landmarks, overlays, and projected state must agree, and the next
recorded action must be available. The report lists checkpointAdjustments
and any restoreFailures. Actions that were never dispatched stay pending.
Historical browser fingerprints that stored the fixture route marker inside
the hierarchy still require the same marker, hierarchy, and offered controls.
The optional journeys map gives each name a completion-plan path relative
to the catalog. --journey checks that plan during discovery and verifies it
again on replay. A previously verified named journey keeps its exact route.
Browser controls covered by a sheet or mock keyboard remain pending and are
counted in deferredOccluded. Set coverageGroup on equivalent fixture roots
with the same reset origin and action policy to reuse verified transitions.
Run roots sequentially within a group so later roots can read earlier coverage.
Use a new fixture identity if its data or side effects change.
For cross-build reuse, set the same coverageRevision on catalogs with the
same reset data and action side effects, then use --from-build. The crawler
uses stable element IDs and signatures to reopen changed actions and retain
other verified actions on the same screen. Set interactionVersions as
{"element-id": {"tap-on": "v2"}} when the expected behavior changes
without an accessible change. A stale receipt lists the recorded path steps
that require re-verification. The old graph retains its original evidence.
--recover offers available fixture actions to the planner after a rejection.
The catalog can name landmarks, terminalLandmarks, a fixture-scoped state
projection, screenshots, and a sanitized Mimic trace. Screenshots include
the starting checkpoint and each reached screen.
Use routeReadyIds to wait for visible browser test IDs before saving a screen.
Each key is an exact route path. Each value lists the IDs that must be visible.

Give crawl --database to save the frontier, verified paths and run receipts
in SQLite. If the fixture's graph file is absent, crawl restores it from the
database. The existing graph directory still holds observations and screenshots.
Use dataset import to add saved crawls and their recording receipts. A repeated
import of the same graph reuses its existing database rows. Add --runs-only to
link published recordings to a newer index while preserving its saved crawl
graphs. Dataset journey
returns the saved ordered steps and completion checks for an exact fixture,
platform and build.

Dataset detached ranks missing edges by the pending actions behind their
archived paths. Each candidate includes a rooted witness for replay. A pending
action can have several witnesses. The attributed total counts each action once.

Dataset archive compresses each screenshot losslessly and writes a tar with
its manifest. Dataset stage pushes screenshots.tar, crawl.sqlite or
crawl.sqlite.gz, fixtures.tar, probe.json and SHA256SUMS to an immutable
evidence ref for the supplied source revision. The hosted evidence workflow
checks the checksums and publishes the tar and SQLite index.
Link-artifact downloads it, verifies the files and records the archive and
image references in SQLite. Screenshot reads the saved reference and writes
the verified WebP file.

Dataset compare reports ordered steps, the shortest verified route, recorded
action timing, time to completion on an exact replay, and replay deviations.
To save exact before and after frames even when the hierarchy fingerprint is
unchanged, enable captureTransitions in the crawl fixture.

Fixture serve uses the local web export and prints paths for desktop-empty,
desktop-populated and app-scenarios, which a --targets visit opens. The two
desktop fixtures use a read-only loopback backend and a mock paired
desktop session. Use the generated catalog with --journey desktop-workspaces.
The empty fixture reaches the empty workspace view. The populated fixture
opens a seeded review chat.

Dataset compact-archive builds one lossless screenshot tar from existing archives. It
keeps the captures selected by the SQLite index and deduplicates identical
WebP bytes without recompressing. Missing or ambiguous references fail the run.

Options:
  --device NAME       Attach to a provisioned device or browser session.
                      Browser creates and closes a disposable session when omitted.
  --ios-driver NAME   Select appium or idb for iOS.
```

### `wf ui fuzz`

Run from the checkout. The driver uses the existing platform harness verbs and
returns structured UI observations. The iOS and Android fixtures must already
be provisioned.

```sh
wf ui fuzz probe --platform ios --device "$SIMULATOR_UDID" --ios-driver appium --tap-text '^Options$'
```

```text
Usage: wf ui fuzz probe|explore|record|replay --platform browser|ios|android [options]
       wf ui fuzz test feature GOAL --platform browser|ios|android --store DIRECTORY [options]
       wf ui fuzz queue run --socket PATH --events FILE --platform browser|ios|android --candidate-text LABEL [options]
       wf ui fuzz queue add GOAL --socket PATH [--expect-text LABEL] [--expect-command COMMAND]
       wf ui fuzz queue steer NOTE --socket PATH
       wf ui fuzz queue stop --socket PATH

Observe a fixture through a platform harness. Optionally open its URL and tap
one element, then observe again. The result is one JSON object with the
fuzzer-probe/1 schema and the native harness observations.

Explore uses MiniMax through OpenCode to choose one visible control from
the approved labels. It reports the chosen action and the result using
fuzzer-explore/1. Set MINIMAX_API_KEY in the process environment.

Record saves a verified segment from a JSON plan. Replay looks up that segment
by fixture, platform, starting checkpoint and feature. Provision the fixture
at the requested checkpoint before replay. Replay checks that the starting
and ending landmarks settle. It reports deviations when an action fails or
the destination differs. An approved recovery can save a separate candidate.

Completion plans can combine current UI landmarks, Mimic HTTP evidence,
fixture mock calls, named Orca spans and state projections with all or any. Record indexes
validated command names, and replay can search by command.

Test runs the catalog's cases for the named feature. It replays verified
segments first and uses the text planner for uncovered cases. New paths
are promoted after verification in a fresh fixture. Each case reports
replayed, passed-with-assistance, or condition-unmet.

Queue run keeps one harness session open. Add submits a prose goal, optionally
with a literal visible label or a successful command from --command-trace.
Steer gives the active goal a note for its next decision. The events file
receives ready, started, action, finished
and stopped JSON lines. Stop drains the queue and closes the runner.
Use wf --performance ui fuzz queue run to capture nested accessibility,
Mimic, model, screen receipt and tap spans in the shared OTLP receiver.
Job start and finish carry the same epoch-millisecond clock as Mimic trace
events, so one continuous recording can be correlated with multiple goals.
Give the completion condition in the goal text, for example "Find the
control that invokes get_file_metadata". The model can finish when it cites
a visible approved fixture label or a successful command in the live trace.
When the goal names a command such as get_file_metadata, completion requires
that command's successful receipt. A screen label alone leaves the goal unmet.
Use --expect-text or --expect-command for an explicit deterministic check.
With --min-actions N on the runner, the model can finish with evidence at
any point. It can stop as unmet after N actions or once choices run out.
On iOS, --fixture-anchor LABEL enables full accessibility-tree observations
on screens showing that fixture marker. The model can tap discovered
navigation controls there. Use --candidate-text for the exact entry or
return controls on surrounding screens.
Use --ios-app-tree APP_LABEL to discover controls across the named app,
including sheets and menus that replace the fixture marker. When an
explicit workspace entry is supplied, use it for the workspace picker.
An unmet result records its stop reason, attempted path, last eligible
controls and Mimic evidence. The queue advances to the next goal.
Each action records the selector, the pre-tap screen and a relative path
to its saved accessibility or DOM observation.
For an iOS fixture that needs text input, add --compose TEXT and
--compose-anchor LABEL to the goal. The model can choose to enter that exact
text once when the anchor and a unique empty composer are visible.

Options:
  --device NAME       Attach to a provisioned device or browser session.
                      Browser creates and closes a disposable session when omitted.
  --ios-driver NAME   Select appium or idb for iOS.
  --open URL          Open the fixture URL before observation.
  --tap-id PATTERN    Tap by test ID.
  --tap-text PATTERN  Tap by text or accessibility label.
  --goal TEXT         Describe what to reach with explore.
  --candidate-text T  Approve one visible label for explore. Repeat for more.
  --store DIRECTORY   Path store for record and replay.
  --fixture NAME      Fixture identity for record and replay.
  --feature NAME      Feature reached by the segment.
  --command NAME      Find the shortest verified replay for an observed command.
  --plan FILE         JSON recording plan with start and steps.
  --checkpoint NAME   Starting screen to use for replay.
  --recover-with-text T  Approve one visible label for replay recovery. Repeat for more.
  --validate FILE      JSON completion plan and fixture evidence sources.
  --catalog FILE       Feature catalog for test (default fuzzer-features.json).
  --find-cmds COMMAND  In test feature, discover a path from the case start
                       that produces this successful WebSocket command. Repeat for more.
  --command-trace FILE Live sanitized Mimic trace written by proxy record --trace.
                       Required with --find-cmds. A command case may omit its end
                       checkpoint if an approved landmark remains visible.
```

Record a segment by naming its starting screen, selectors and destination
landmarks. The replay starts from the named checkpoint.

```json
{
  "start": {"screen": "workspace-list", "visible": [{"id": "new-workspace"}]},
  "steps": [
    {
      "tap": {"id": "new-workspace"},
      "arrive": {"screen": "workspace-picker", "visible": [{"id": "workspace-options"}]}
    }
  ]
}
```

```sh
wf ui fuzz record --platform browser --device fixture --store .context/paths --fixture browser-fixture --feature picker --plan .context/picker.json
wf ui fuzz replay --platform browser --device fixture --store .context/paths --fixture browser-fixture --feature picker --checkpoint workspace-list
```

Completion plans combine `all` and `any` groups with `visible`, `http`,
`mock`, `rpc` and `state` checks. Source paths are relative to the plan file.
Run Mimic with a fixture-owned `--trace` JSONL stream and match the route
and optional query key as they appear in the sanitized trace. Mock events
carry `kind: "mock"`, `name` and the fixture's `runId`. For Orca RPCs,
write the local OTLP trace batches as JSONL and match the method name.
The runner reads evidence appended after opening the fixture and excludes
RPC spans started before the run window. When a background call shares
an HTTP route, include a query key that identifies the expected fixture action.

```json
{
  "sources": {"mimic": "traffic.jsonl", "fixture": "mock.jsonl"},
  "runId": "workspace-fixture-run",
  "conditions": {"all": [
    {"visible": {"text": "^Branch name$"}},
    {"http": {"source": "mimic", "method": "GET", "route": "/health", "status": 200, "queryKey": "format"}},
    {"mock": {"source": "fixture", "name": "fixture.created"}}
  ]}
}
```

A successful `rpc` condition indexes the recorded segment by method. Use
`wf ui fuzz replay --command worktree.prefetchCreateBase` with the fixture,
platform, checkpoint and store to replay the shortest verified segment for
that command.

A `state` check compares the requested fields of the latest projection
with the matching `runId` and projection name. Supply `before` and `after`
to check a transition, or just `after` to check the resulting state. The
LeetCode console fixture uses the exported Zod schemas in
`features/leetcode/testing/consoleCasesProjection.ts` to publish a
versioned receipt from the Zustand store. It projects the problem ID, the
custom case IDs and the selected case ID. The flow can write JSONL evidence
when run with `WF_UI_STATE_FILE` and `WF_UI_RUN_ID`.

```json
{
  "sources": {"console": "state.jsonl"},
  "runId": "console-fixture",
  "conditions": {"state": {
    "source": "console",
    "projection": "leetcode.console-cases/1",
    "before": {"selectedCaseId": "bundled:2"},
    "after": {"customCaseIds": ["custom:0"], "selectedCaseId": "custom:0"}
  }}
}
```

Run cases by the feature goal in a fixture catalog. The optional
`--open` URL places a fresh harness session at the case's starting screen.
The catalog names the fixture and cases, defines start and destination
landmarks, and lists the controls the text planner can use.

```sh
wf ui fuzz test feature "open worktree options" --platform browser --open "$FIXTURE_URL" --store .context/paths --catalog .context/fuzzer-features.json
```

```json
{
  "features": {
    "open worktree options": {
      "fixture": "workspace-fixture",
      "cases": [
        {
          "name": "workspace picker",
          "goal": "Open the workspace picker and expand Options.",
          "start": {"screen": "workspace-list", "visible": [{"text": "^New workspace$"}]},
          "end": {"screen": "workspace-options", "visible": [{"text": "^Branch name$"}]},
          "approved": ["New workspace", "Options", "Advanced options"]
        }
      ]
    }
  }
}
```

A case can include a `validate` completion plan relative to the catalog
and a `maxActions` limit. A new path is saved as a candidate and verified
in a fresh fixture before it is saved for later replay. When a saved path
diverges, the result records the first failed action and its recovery.
The run evaluates every case and exits 1 if any condition remains unmet.

## ios

### `wf ios`

The iOS simulator harness with Appium and idb drivers.

<details><summary>Full help</summary>

```text
Usage: wf ios <command> [options]

Select a simulator with --device <UDID> and --driver appium|idb (idb by default). Use wf test prepare-ios
to provision a simulator. Each command returns one JSON line. Use --help on a verb
for its arguments and result.

Simulator:
  hierarchy --device <UDID> --driver appium  list the current accessibility tree as JSON.
  tap-on --id <testID> --device <UDID> --driver appium  tap an element from the tree.
  WF_IOS_DRIVER selects a default for a run, and WF_IOS_APPIUM_URL selects the local Appium server.
  Appium defaults to http://127.0.0.1:4723 and WF_IOS_APP_ID defaults to host.exp.Exponent.

Network:
  trust get|add|remove   read, install or remove one CA on the simulator
  proxy get|set|restore read or change the named Mac network service

Tests:
  test <file.lua> --device <UDID> [--driver appium|idb] [options]
                         runs a Lua test (wf ios test --api lists the script API)
```

</details>

### `wf ios trust`

Manage a session CA on a disposable iOS simulator.

```text
Usage: wf ios trust get|remove --device <UDID> --fingerprint sha256:<hex>
       wf ios trust add --device <UDID> --certificate <PEM-or-DER-file|->

Read, add or remove one test CA on an explicitly selected iOS simulator.
The add command accepts the public certificate on stdin with --certificate -.
Removing an installed root restarts a booted simulator so trustd reloads
the trust store. Other root certificates and app keychain entries remain.

Output: {ok, platform, command, action, device, result: {fingerprint, trusted}}
```

### `wf ios proxy`

Read or restore the Mac proxy used by a disposable iOS simulator.

```text
Usage: wf ios proxy get --device <UDID> --service <name>
       wf ios proxy set --device <UDID> --service <name> --address <loopback:port> --allow-host-proxy
       wf ios proxy restore --device <UDID> --service <name> --snapshot <file|-> --allow-host-proxy

Read or update HTTP and HTTPS proxy settings for the Mac network service
the selected simulator uses. Save the result object of get for restore.
Use --snapshot - to pass that object on stdin. Changing the host network
requires the flag on a developer Mac and macOS administrator privileges.
Use sudo -v before running a managed session when sudo needs authorization.

Output: {ok, platform, command, action, device, result}
```

## log

### `wf lib`

Versioned shared libraries: a service adopts a new version of a library when it is

Usage: `wf lib [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf lib [options] [command]

Versioned shared libraries: a service adopts a new version of a library when it is
ready, so changing a library no longer redeploys every service. libraries.json
(repo root) names the libraries and the registries they publish to and resolve
from; a registry is data there, never a code or manifest rewrite:
  {"registries": [{"alias", "kind", "url", "tokenEnv", "publish", "indexUrl"}],
   "libraries":  [{"name", "kind", "path", "registry"}]}
kind is cargo-sparse, crates-io, npm or npm-tarball. url may be `env:NAME`, read
from that variable (the environment, then the vault), because a link carrying a
credential is never printed or committed. tokenEnv names the
variable holding the publish credential. indexUrl (git-sparse registries) is the literal
base of the registry's public sparse index (`https://raw.githubusercontent.com/<owner>/<repo>/dev/registry/index/`),
not a secret: Cargo records it in Cargo.lock, and the index is read from it with a plain GET.
publish names the adapter that releases
there: git-sparse (our registry/ directory of this repository: a static Cargo sparse registry),
cargo-publish (`cargo publish --registry <alias>`: crates.io and any registry with
Cargo's publish API), or null for a read-only registry. npm-publish and
npm-tarball are named but not built yet.

The git registry (alias mla) is the registry/ directory of this repository: the
index at registry/index/ (config.json and one file per crate) and the .crate files at
registry/crates/<name>/<version>.crate. The libraries are public source, so a release publishes only
files git tracks, committed, from a HEAD origin/dev already holds, with no credential-shaped
string in them; anything else stops the release before it uploads. Readers (Cargo, `status`)
fetch it with a plain GET (indexUrl); Cargo's config.json sends downloads to
<registry>/crates/. `release` commits and pushes the entry to dev; no link is needed.

Every service and CLI depends on a library by version and registry (`telemetry = { version =
"0.1", registry = "mla" }`), never by path; `wf check` refuses a path dependency on a library
(budget versioned-library-path-deps). Only a library's own manifest names a sibling by path,
beside its version and registry. A service adopts a release by raising that version and
committing its Cargo.lock, so a library edit with no release moves no image. To edit a
library against a service without a release, patch it for one cargo call and do not commit the
lockfile change: `cargo test --config 'patch.mla.service-kit.path="../service-kit"'` run in the
service's workspace. Release in dependency order (telemetry, then service-kit).

Every verb prints one JSON object on stdout and never prompts. A failure prints
{ok: false, error, next} and exits 1; a malformed line exits 2.

Options:
  -h, --help                  display help for command

Commands:
  release <library> <bump>    Bump the crate, publish it, write its index
  status                      Per library: the latest release and the version
                              each service pins
  outdated [options]          Per library: manifest, latest release and the
                              consumers pinned below it
  retarget <library> <alias>  Point every consumer of a library at a registry
  help [command]              display help for command
```

</details>

### `wf lib release`

Release a library from libraries.json: <bump> is major, minor or patch. The

Usage: `wf lib release [options] <library> <bump>`

<details><summary>Full help</summary>

```text
Usage: wf lib release [options] <library> <bump>

Release a library from libraries.json: <bump> is major, minor or patch. The
crate's [package] version is raised, the library's registry adapter publishes it,
and when that fails the manifest is put back. A version is never replaced: a
second release of a version is refused before anything is touched, and a fix is
a new version.

git-sparse: the sparse layout under registry/ of this repository (crates/, index/, index/config.json): `cargo package`
the crate, store crates/<name>/<version>.crate, append the version to the crate's sparse index file
(index/1/a, index/2/ab, index/3/a/abc, index/ab/cd/abcd...) and write index/config.json; then the
entry is committed with the raised manifest and its Cargo.lock and pushed to dev, and readers fetch it at indexUrl (raw.githubusercontent.com). config.json's
`dl` is <registry base>/crates/{crate}/{version}.crate, derived from indexUrl; it has no api field. The checkout must
hold the registry as origin/dev does; a failed commit or push removes what was written. No link is needed. Before anything is touched the release refuses: a HEAD that
origin/dev does not hold, a file of the package that git does not track or that differs
from HEAD, a manifest without an `include` list (a library ships only the paths it names), any
file with a credential-shaped string (a private key, a GitHub, AWS, Slack or provider key, a
JWT, a bearer token, a signed link, an Oracle id, a secret-named value assigned a literal) and any
file holding a value the vault holds (the vault must be readable): the repository is public, so the registry may
hold only what the public repository holds. A hit is fixed by reading the value at runtime, never by
skipping the release.
cargo-publish: `cargo publish --registry <alias>` with the registry and its token
passed in the environment of that one child. A library whose own dependencies on
other libraries are still paths is refused by cargo packaging: release in
dependency order.

Output: one JSON object on stdout {ok, crate, previous, version, bump, registry,
publisher, objects, checksum, bytes, warnings}; objects are the keys written
(git-sparse), checksum the sha256 of the .crate. cargo-semver-checks is not
run yet; the warning says so. A failure prints {ok: false, error, next}.

Arguments:
  library   a name in libraries.json (rust kind)
  bump      major, minor or patch

Options:
  -h, --help  display help for command
```

</details>

### `wf lib status`

Per library: what its registry holds and the version each service pins, read

Usage: `wf lib status [options]`

<details><summary>Full help</summary>

```text
Usage: wf lib status [options]

Per library: what its registry holds and the version each service pins, read
from every tracked Cargo.lock of the working tree (a library's own workspace
lockfile is the library, not a service). Reads only; the index is read with a plain GET
at the registry's public indexUrl, so no link and no tailnet are needed.

Output: one JSON object on stdout:
  {ok, error, libraries: [{name, kind, path, registry, latest, released, note,
    pins: [{service, lockfile, version, source, behind}]}]}
latest is the highest version not yanked, null when the registry is not read by
status or holds nothing; released lists every version in the index. source is
`path` (not migrated yet), `mla` or `crates-io`; behind counts the released
versions newer than the pin, null for a path pin. A registry URL is never
printed. ok is false, with exit 1, when the store could not be read (error says
why); the pins are still listed.

Options:
  -h, --help  display help for command
```

</details>

### `wf lib outdated`

Per library: the manifest version, the latest release and which consumers lag.

Usage: `wf lib outdated [options]`

<details><summary>Full help</summary>

```text
Usage: wf lib outdated [options]

Per library: the manifest version, the latest release and which consumers lag.
Built on `status`: the index is read with a plain GET at the registry's public
indexUrl, every tracked Cargo.lock is read for the pins and every tracked
Cargo.toml for the `version` requirements on a registry dependency. Reads only;
a lagging consumer is a finding in the output, not a failure.

Output: one JSON object on stdout:
  {ok, error, summary: {libraries, withLaggingConsumers, manifestMismatches},
   libraries: [{name, manifest, latest, manifestMatchesLatest,
     pinnedBelowLatest: [{service, pinned, behind}],
     requirements: [{manifest, req, matchesLatest}], note}],
   thirdParty: {checked, note}}
manifestMatchesLatest is false when the crate's manifest is not the latest
release (a release leaves them equal; see
docs/solutions/architecture/library-versioning.md). thirdParty.checked is
always false: a crates.io lookup per dependency is not cheap, so run
`cargo outdated` in a library's workspace for those. ok is false, with exit 1,
when the registry's index could not be read.

Options:
  --json      accepted and ignored: the output is always JSON
  -h, --help  display help for command
```

</details>

### `wf lib retarget`

Point every consumer of a library at a registry named in libraries.json. In each

Usage: `wf lib retarget [options] <library> <alias>`

<details><summary>Full help</summary>

```text
Usage: wf lib retarget [options] <library> <alias>

Point every consumer of a library at a registry named in libraries.json. In each
tracked Cargo.toml the dependency line gets `registry = "<alias>"`, or, for a
crates-io registry, loses it (a line left as just a version becomes `name = "1.2.3"`).
Path and git dependencies and lines that inherit from the workspace are left and
listed. The `[registries.<alias>] index` entry of each changed workspace's
.cargo/config.toml is regenerated from libraries.json, written literally from
indexUrl (the registry's public index, so no credential); a registry with no indexUrl whose url is
`env:NAME` (a credential) gets nothing written and the output says which
CARGO_REGISTRIES_<ALIAS>_INDEX to build with. libraries.json records the new
alias. Idempotent. npm libraries and .npmrc are not handled yet.

Output: one JSON object on stdout {ok, library, registry, previous, changed:
[{manifest, table, from, to}], skipped: [{manifest, table, why}], configs:
[{workspace, alias, written, file | why}]}.

Arguments:
  library   a name in libraries.json (rust kind)
  alias     a registry alias in libraries.json

Options:
  -h, --help  display help for command
```

</details>

### `wf buoy`

Buoy's device and app tools from the shell, with no MCP client in between: it starts the pinned Buoy MCP server, calls one tool and prints one JSON line.

Usage: `wf buoy [options] [command]`

Examples:

```sh
wf buoy devices
```

<details><summary>Full help</summary>

```text
Usage: wf buoy [options] [command]

Buoy's device and app tools from the shell, with no MCP client in between: it
starts the pinned Buoy MCP server, calls one tool and prints one JSON line.
Steps and open items: docs/runbooks/buoy.md

Options:
  -h, --help                  display help for command

Commands:
  tools [options]             List the tools the Buoy server offers.
  call [options] <tool> [arguments]
                              Call one tool with its arguments as one JSON
                              object (list_devices, run_flow, screen_recording).
  devices [options]           Shorthand for `call list_devices`.
  doctor [options]            Shorthand for `call buoy_doctor`.
  help [command]              display help for command
```

</details>

### `wf buoy start`

Start Expo in `frontend/mla-tamagui` with Buoy's license key in the environment. A native session requires `BUOY_LICENSE_KEY` (from the environment or the vault), which Metro receives as `EXPO_PUBLIC_BUOY_KEY`; `EXPO_PUBLIC_BUOY=off` starts a deliberately Buoy-free session, and web needs no key.

Usage: `wf buoy start [expo options]`

Examples:

```sh
wf buoy start --ios
```

<details><summary>Full help</summary>

```text
Usage: wf buoy start [expo options]

Start Expo in frontend/mla-tamagui. A native session requires BUOY_LICENSE_KEY
from the environment or the vault. Metro receives it as EXPO_PUBLIC_BUOY_KEY.
Use EXPO_PUBLIC_BUOY=off for a deliberately Buoy-free session. Web needs no key.
```

</details>

### `wf buoy tools`

List the tools the pinned Buoy MCP server offers, each with the first line of its description.

Usage: `wf buoy tools [options]`

| Option | Meaning |
|---|---|
| `--wait-ms <ms>` | pause after the server starts, before the request (default: "6000") |
| `--timeout-ms <ms>` | how long to wait for the answer (default: "120000") |

Examples:

```sh
wf buoy tools
```

<details><summary>Full help</summary>

```text
Usage: wf buoy tools [options]

List the tools the pinned Buoy MCP server offers, each with the first line of
its description. Prints {ok, command, tool, ms, result:{count, tools}}.

Options:
  --wait-ms <ms>     pause after the server starts, before the request
                     (default: "6000")
  --timeout-ms <ms>  how long to wait for the answer (default: "120000")
  -h, --help         display help for command
```

</details>

### `wf buoy call`

Call one Buoy tool and print {ok, command, tool, ms, result}; the arguments are one JSON object.

Usage: `wf buoy call [options] <tool> [arguments]`

| Option | Meaning |
|---|---|
| `--wait-ms <ms>` | pause after the server starts, before the request (default: "6000") |
| `--timeout-ms <ms>` | how long to wait for the answer (default: "120000") |

Examples:

```sh
wf buoy call list_devices
```

<details><summary>Full help</summary>

```text
Usage: wf buoy call [options] <tool> [arguments]

Call one Buoy tool and print {ok, command, tool, ms, result}. The result is the
tool's own JSON; text the server adds beside it comes back as `notices`. The
arguments are one JSON object, e.g. wf buoy call run_flow '{"steps":[...]}'.
It exits 1 with the server's message when the tool fails or does not answer.

The server is started from the app's folder (frontend/mla-tamagui), where it
reads EXPO_PUBLIC_BUOY_KEY from its environment or .env.local, and the
`--wait-ms` pause gives it time to admit the account before the request.

Options:
  --wait-ms <ms>     pause after the server starts, before the request
                     (default: "6000")
  --timeout-ms <ms>  how long to wait for the answer (default: "120000")
  -h, --help         display help for command
```

</details>

### `wf buoy devices`

The apps Buoy sees, as `wf buoy call list_devices` prints them.

Usage: `wf buoy devices [options]`

| Option | Meaning |
|---|---|
| `--wait-ms <ms>` | pause after the server starts, before the request (default: "6000") |
| `--timeout-ms <ms>` | how long to wait for the answer (default: "120000") |

Examples:

```sh
wf buoy devices
```

<details><summary>Full help</summary>

```text
Usage: wf buoy devices [options]

The apps Buoy sees, as `wf buoy call list_devices` prints them.

Options:
  --wait-ms <ms>     pause after the server starts, before the request
                     (default: "6000")
  --timeout-ms <ms>  how long to wait for the answer (default: "120000")
  -h, --help         display help for command
```

</details>

### `wf buoy doctor`

What `buoy_doctor` reports: versions, the broker, whether an account was admitted, the apps and phones, and the Desktop log.

Usage: `wf buoy doctor [options]`

| Option | Meaning |
|---|---|
| `--wait-ms <ms>` | pause after the server starts, before the request (default: "6000") |
| `--timeout-ms <ms>` | how long to wait for the answer (default: "120000") |

Examples:

```sh
wf buoy doctor
```

<details><summary>Full help</summary>

```text
Usage: wf buoy doctor [options]

What `buoy_doctor` reports: versions, the broker, whether an account was
admitted, the apps and phones, and the Desktop log. Start here when `devices`
is empty.

Options:
  --wait-ms <ms>     pause after the server starts, before the request
                     (default: "6000")
  --timeout-ms <ms>  how long to wait for the answer (default: "120000")
  -h, --help         display help for command
```

</details>

### `wf log`

Emit structured log lines to BetterStack (`wf log emit`, also shipped as the static `logger` binary)

Usage: `wf log [options] [command]`

Examples:

```sh
wf log
```

<details><summary>Full help</summary>

```text
Usage: wf log [options] [command]

Emit structured log lines to BetterStack (`wf log emit`, also shipped as the
static `logger` binary)

Options:
  -h, --help      display help for command

Commands:
  emit [options]  Print one structured log line and send it to BetterStack;
                  exits 1 when it could not be sent.
  help [command]  display help for command
```

</details>

### `wf log emit`

Print one structured log line (stderr for warn and error) and send it to BetterStack; the last stdout line is {"sent":...}, and it exits 1 with the reason when the line could not be sent.

Usage: `wf log emit [options]`

| Option | Meaning |
|---|---|
| `--service <name>` | BetterStack app / OTel service.name, e.g. cloud-init |
| `--message <message>` | static event name, e.g. redeploy.started |
| `--level <level>` | log level (info&#124;debug&#124;warn&#124;error) (default: "info") |
| `--host-label <label>` | VM host label (light/heavy), attached as metadata |
| `--attr <key=value>` | repeatable structured metadata field (default: {}) |

Examples:

```sh
wf log emit 
```

<details><summary>Full help</summary>

```text
Usage: wf log emit [options]

Print one structured log line (stderr for warn and error) and send it to
BetterStack; the last stdout line is {"sent":...}, and it exits 1 with the
reason when the line could not be sent.

Options:
  --service <name>      BetterStack app / OTel service.name, e.g. cloud-init
  --message <message>   static event name, e.g. redeploy.started
  --level <level>       log level (info|debug|warn|error) (default: "info")
  --host-label <label>  VM host label (light/heavy), attached as metadata
  --attr <key=value>    repeatable structured metadata field (default: {})
  -h, --help            display help for command
```

</details>

## `wf perf`

### `wf perf renders`

Run the render-budget and unmount leak flow tests from the app and its feature packages.

```text
wf perf renders [--skin tamagui|orca] [--json]
wf perf renders --journey tamil-review [--skin tamagui|orca] [--out <report.json>] [--json]
```

Tamil Review uses the same flow benchmark locally and in CI. The artifact records open and Reveal counts and breaks pointer input into hover, press, release and leave.

### `wf perf frames`

Collect native frame timing and memory growth on a local iOS simulator or Android emulator. Start the app on the selected device before recording.

```text
Usage: wf perf frames --platform ios|android --device <id> --url <base> [--journey <name>] [--baseline <report.json>] [--out <dir>] [--spans <port>] [--runs <n>] [--record <mode>] [--json]

Measure frame timing and memory growth with the app running on the selected iOS simulator or Android emulator.
Pass the simulator UDID or adb serial and the app's deep-link base. Routes are appended to the base.
--runs defaults to the scenario's count. --record accepts initial, current, both or none (default none).
--journey runs a shared Lua journey (tamil-review, home, leetcode-collection, leetcode-editor,
leetcode-settings, tamil-library, tamil-write, coding-agent, dashboards, settings), discards one warmup,
and reports the scroll and per-cycle memory samples without applying the route sweep's baseline.
--baseline compares a saved JSON report from the same journey, version, platform and device.
--out retains the iOS simulator recordings and harness reports. iOS reports captured-frame cadence, while Android reports gfxinfo.
--spans runs the span receiver of `wf --performance` on that loopback port around the journey and keeps what the app sends in
<out>/spans.sqlite, beside the recordings; the app is built with EXPO_PUBLIC_TRACE_LOOPBACK_URL=http://127.0.0.1:<port>
(http://10.0.2.2:<port> for an Android emulator). Check its screens with `wf test run --performance --check-screens --db <out>/spans.sqlite`.
The JSON result contains the commit, run count, environment and metrics.
```

Tamil Review uses the same Lua journey on both platforms. It discards one warmup, measures scrolling in the alphabet list, and samples memory after each of five Review cycles. Save the JSON report and pass it as `--baseline` on a subsequent run to see median deltas. Keep the simulator or emulator settings and build mode fixed between runs. The comparison is report-only.

On the local Mac, run `wf test prepare-ios --fresh wf-perf-tamil-review --expo-go` and use the returned UDID. If idb returns an empty accessibility tree, use the harness's XCTest driver:

```sh
export WF_IOS_INPUT_RUNNER="$(wf test prepare-ios --build-input | jq -er .xctestrun)"
export WF_IOS_XCTEST_DRIVER=1
wf test prepare-ios --device "$UDID"
```

The iOS journey measures captured-frame cadence using the harness recording and `ffprobe`. Use `--out` with a fresh directory to retain the recording and its report. Linux CI's `android-performance` job collects Android `gfxinfo` timing using the update from the same workflow and publishes the JSON as an artifact.

### `wf perf stream`

Receive one sample per second from the app's perf recorder and serve them live; prints one JSON line with the address, then runs until stopped.

```text
wf perf stream [--port 8099] [--log <samples.jsonl>] [--site <dashboard dist dir>] [--host-process <name>] [--functions-from <metro host:port>]
```

Routes: `POST /samples`, `GET /poll?from=N`, `GET /summary.json`, `GET /export.json`, `POST /clear`. `--log` appends every sample to a JSONL file, `--site` serves the built dashboard, `--host-process` fills a zero CPU or memory reading from the host's reading of matching processes, `--functions-from` samples the JS thread over Hermes' debugger protocol through Metro's inspector for per-function self time.

### `wf perf history`

Successful Tamil Review benchmarks write one run (`PERF_RUN`) with its metrics, samples and memory series (`PERF_FRAMES`) through `perf-store` to `clis/app-bench/history.sqlite` locally and to the job ledger in CI. The span receiver of `wf --performance` writes the same file. Set `WF_PERFORMANCE_DB` to select a local file or `off` to disable collection. Set `WF_FRAME_PROFILE` to a stable name for a specific machine and simulator configuration.

```sh
wf perf history --sync
wf perf history --import path/to/frames.json
sqlite3 clis/app-bench/history.sqlite 'SELECT SOURCE, PLATFORM, JOURNEY, RECORDED_AT, METRICS_JSON FROM PERF_RUN JOIN PERF_FRAMES ON PERF_RUN_ID = ID ORDER BY RECORDED_AT'
```

`--sync` uses authenticated `gh` to import recent retained CI artifacts. With the CI ledger key available, `wf perf history --share` adds local measurements to the shared CI ledger. CI's performance section shows the latest medians and deltas for each profile and up to two charts for comparable frame timing and memory series.

### `wf perf report`

One call that says what the recorded measurements show, so an agent can optimise from it and see progress over time. Each run is compared with `--baseline` (`previous`, the run before it measured the same way; `main`, the newest earlier hosted run measured the same way; or a perf run id), and every metric that moved more than `--threshold` percent is `regressed` or `improved`. The regressions are stored through `perf-store` as well, so the dashboard reads them. Exits 2 when nothing matches.

```text
wf perf report [--run <ci-run-id> | --journey <name> --platform <ios|android|react|...>] [--baseline <perf-run-id|previous|main>] [--threshold <pct>] [--trend <n>] [--out <path>] [--json]
```

`--out <path>` also writes the JSON document to that file (parent directories are created, the file is replaced atomically), whatever the print mode is. The CI Pages job writes `perf/report.json` this way for the perf dashboard.

`--json` prints one document: `schema` (1), `generatedAt` (epoch seconds), `source` (the database path), `summary` (`regressed`, `improved`, `same`) and `reports`, one per journey and platform with `run`, `frames` (with its `metrics` series), `profile` (screen and interaction summaries), `resources`, `spans` (flattened depth first, each with a `depth`), `baseline`, `regressions` (`metric`, `baseline`, `value`, `delta_pct`, `verdict`) and `trend` (metric to its newest `--trend` points `run_id`, `sha`, `recorded_at`, `value`, oldest first). The types are in `dbs/perf-store/bindings/`.

### `wf test run --performance --serve`

Runs the OTLP receiver of `wf --performance` until interrupted, for an app on a phone or simulator to export spans to; each session is one `app-session` run in the local database. `--host` (default `127.0.0.1`) and `--port` (default 4318) choose the address. It prints one JSON line with the endpoint. See `docs/runbooks/performance-traces.md`.

### `wf perf seal`

`wf perf seal install` registers a git clean/smudge filter in this repository and routes `clis/app-bench/history.sqlite` through it in `.gitattributes`. The working tree keeps the plain database, and git stores it sealed with XChaCha20-Poly1305 under `CI_DB_KEY`. The same database always seals to the same bytes, so an unchanged file never shows as modified. A commit stops when the key is missing, so the plain file is never committed. A checkout without the key leaves the file sealed and warns.

```sh
wf perf seal install
wf perf seal install --path other.sqlite --wf /path/to/wf
```

`clean` and `smudge` are the filter's two steps, reading stdin and writing stdout.

## bench

### `wf bench drivers`

Run the Tamil library journey with both wf and Maestro in alternating order. Pass `--platform`, `--url` and a fresh `--out` directory. A native run also requires `--device` and `--app-id`. Each attempt keeps its exit status, process samples, timing and artifacts. Prefix the command with `wf --performance` in place of `wf` for OpenTelemetry capture.

### `wf bench reports`

Run `wf bench reports build` to generate the offline benchmark library. Run `wf bench reports check` to validate the canonical JSON, evidence paths and generated views. Both return JSON and exit nonzero on failure.

### `wf bench agent-proof`

Agent proof: an agent gets a fixed four-step task (open <base>/leetcode/two-sum, wait for the Run Local button, tap it, wait for the outcome totals and assert they say "passed"; the autofocused editor's keyboard is lowered with Done first) plus the full `wf <harness> test --api` text, answers with one Lua script, and the script runs recorded: `wf <p> test <lua> --env base=<url>`. Pass = the script exits 0. Exit 0 when it passed, 1 otherwise.

Usage: `wf bench agent-proof --arm <name> --base <url> [options]`

| Option | Meaning |
|---|---|
| `--arm <name>` | sonnet, opencode or scripted |
| `--base <url>` | the app's web root, e.g. http://127.0.0.1:8810/mla-tamagui |
| `--out <dir>` | where <arm>-answer.txt, <arm>.lua, <arm>-run.log, <arm>-waits.jsonl and the <arm>-rec/ recording go (default: .agents/tmp/agent-proof/<ms>) |
| `--platform <name>` | browser (default) or android |
| `--script <file>` | the scripted arm's script |
| `--timeout <s>` | the agent's time limit (default: 600) |

Examples:

```sh
wf bench agent-proof
```

<details><summary>Full help</summary>

```text
Usage: wf bench agent-proof --arm <name> --base <url> [options]

Agent proof: an agent gets a fixed four-step task (open <base>/leetcode/two-sum,
wait for the Run Local button, tap it, wait for the outcome totals and assert
they say "passed"; the autofocused editor's keyboard is lowered with Done
first) plus the full `wf <harness> test --api` text, answers with one Lua
script, and the script runs recorded: `wf <p> test <lua> --env base=<url>`.
Pass = the script exits 0. Exit 0 when it passed, 1 otherwise.

Arms:
  sonnet     claude -p --model sonnet --output-format json (no tools, no MCP,
             outside the repo); cost and tokens from its JSON
  opencode   the cheap-model ladder (`wf rca ask`'s rotation, read-only, caller
             agent-proof); the first rung that answers
  scripted   no agent: runs --script (default
             e2e/agent-proof.lua), the floor

Options:
  --arm <name>       sonnet, opencode or scripted
  --base <url>       the app's web root, e.g. http://127.0.0.1:8810/mla-tamagui
  --out <dir>        where <arm>-answer.txt, <arm>.lua, <arm>-run.log,
                     <arm>-waits.jsonl and the <arm>-rec/ recording go
                     (default: .agents/tmp/agent-proof/<ms>)
  --platform <name>  browser (default) or android
  --script <file>    the scripted arm's script
  --timeout <s>      the agent's time limit (default: 600)
  -h, --help         display help for command

Prints one JSON object:
  {"arm": string, "model": string, "agentS": number, "runS": number,
   "wallS": number, "passed": boolean, "costUsd"?: number, "tokens"?: number,
   "script": string, "recording": string|null, "error"?: string}
agentS is the agent's answer time (0 for scripted), runS the harness run's time,
wallS their sum. Every budgeted device wait (assert_visible, extended_wait_until) of the run is one line
{"call","sel","ms","ok","budgetMs","platform"} in <out>/<arm>-waits.jsonl
(WF_WAIT_LOG=<file> does the same for any `wf android test` or `wf browser test`).
```

</details>

#### `wf bench cli`

Measure CLI cold start, wall time and peak RSS per command (python3 rusage, fresh process per run) plus bundle and node_modules footprint. Set WF_BIN to bench another binary.

Usage: `wf bench cli [options]`

| Option | Meaning |
|---|---|
| `--runs <n>` | runs per target (default: "5") |
| `--no-footprint` | skip the bundle and node_modules footprint (counting node_modules takes about a minute on a full install) |
| `--live` | also run commands that touch the network or the VM |
| `--out <file>` | also write the JSON report to this file |

Examples:

```sh
wf bench cli --deps
```

<details><summary>Full help</summary>

```text
Usage: wf bench cli [options]

Measure CLI cold start, wall time and peak RSS per command (python3 rusage,
fresh process per run) plus bundle and node_modules footprint. Set WF_BIN to
bench another binary.

Options:
  --runs <n>      runs per target (default: "5")
  --no-footprint  skip the bundle and node_modules footprint (counting
                  node_modules takes about a minute on a full install)
  --live          also run commands that touch the network or the VM
  --out <file>    also write the JSON report to this file
  -h, --help      display help for command
```

</details>

### `pnpm --filter mla-tamagui run build:editor-bundle`

Rebuild the code editor's CodeMirror bundle (cm6Bundle.ts) from cm6Bundle.src.ts; --check fails when the committed one is stale

Usage: `pnpm --filter mla-tamagui run build:editor-bundle [options]`

| Option | Meaning |
|---|---|
| `--check` | Only report whether the committed bundle matches a fresh build |

Examples:

```sh
pnpm --filter mla-tamagui run build:editor-bundle [--check]
```

<details><summary>Full help</summary>

```text
Usage: pnpm --filter mla-tamagui run build:editor-bundle [options]

Rebuild the code editor's CodeMirror bundle (cm6Bundle.ts) from
cm6Bundle.src.ts; --check fails when the committed one is stale

Options:
  --check     Only report whether the committed bundle matches a fresh build
  -h, --help  display help for command
```

</details>

## knowledge

### `wf knowledge`

docs/solutions knowledge index (rank, index, stale) and the Gemini Gem context bundle (index --gemini)

Usage: `wf knowledge [options] [command]`

Examples:

```sh
wf knowledge index --gemini --dry-run
```

<details><summary>Full help</summary>

```text
Usage: wf knowledge [options] [command]

docs/solutions knowledge index (rank, index, stale) and the Gemini Gem context
bundle (index --gemini)

Options:
  -h, --help                display help for command

Commands:
  rank [options] <files...>  Rank docs/solutions learnings relevant to these
                             files
  stale [options]           List learnings not touched in --days
  index [options]           Rebuild the docs/solutions index; with --gemini, build
                            one ARCHITECTURE.md + repomix bundle and upload it
                            over one Drive file for the Gemini Gem
  help [command]            display help for command
```

</details>

#### `wf knowledge index`

Rebuild the docs/solutions index; with --gemini, build one ARCHITECTURE.md + repomix bundle and upload it over one Drive file for the Gemini Gem

Usage: `wf knowledge index [options]`

| Option | Meaning |
|---|---|
| `--write` | write the docs/solutions index file instead of printing it |
| `--gemini` | build the Gemini Gem context bundle (repomix --compress skeleton, ARCHITECTURE.md drafted by `wf rca ask`, the full repomix pack, one upload) |
| `--remote <dest>` | --gemini: <drive-folder-id>/<file-name> (credential: the gcloud login with Drive access) or local:<dir>/<file-name> (default: $GEMINI_CONTEXT_REMOTE) |
| `--prompt <path>` | --gemini: the ARCHITECTURE.md prompt (default: "docs/gemini-context/architecture-prompt.md") |
| `--cache-dir <path>` | --gemini: gitignored scratch dir for the skeleton, the pack and the bundle (default: ".gemini-context-cache") |
| `--manifest <path>` | --gemini: committed record of the last upload (default: "docs/gemini-context/manifest.json") |
| `--no-summary` | --gemini: reuse the cached ARCHITECTURE.md, skip the model (no cache: falls back to a full summary run) |
| `--dry-run` | --gemini: build the bundle, skip the upload and the manifest |

Examples:

```sh
wf knowledge index --gemini --dry-run
wf knowledge index --gemini --no-summary --remote local:/tmp/gem/repomix-context.md
```

<details><summary>Full help</summary>

```text
Usage: wf knowledge index [options]

Rebuild the docs/solutions index; with --gemini, build one ARCHITECTURE.md +
repomix bundle and upload it over one Drive file for the Gemini Gem

Options:
  --write             write the docs/solutions index file instead of printing it
  --gemini            build the Gemini Gem context bundle (repomix --compress
                      skeleton, ARCHITECTURE.md drafted by `wf rca ask`, the
                      full repomix pack, one upload)
  --remote <dest>     --gemini: <drive-folder-id>/<file-name> (credential: the
                      gcloud login with Drive access) or local:<dir>/<file-name>
                      (default: $GEMINI_CONTEXT_REMOTE)
  --prompt <path>     --gemini: the ARCHITECTURE.md prompt (default:
                      "docs/gemini-context/architecture-prompt.md")
  --cache-dir <path>  --gemini: gitignored scratch dir for the skeleton, the
                      pack and the bundle (default: ".gemini-context-cache")
  --manifest <path>   --gemini: committed record of the last upload (default:
                      "docs/gemini-context/manifest.json")
  --no-summary        --gemini: reuse the cached ARCHITECTURE.md, skip the model (no cache: falls back to a full summary run)
  --dry-run           --gemini: build the bundle, skip the upload and the
                      manifest
  -h, --help          display help for command
```

</details>

#### `wf knowledge rank`

Rank docs/solutions learnings relevant to these files

Usage: `wf knowledge rank [options] <files...>`

| Option | Meaning |
|---|---|
| `--limit <n>` | max hits |

Examples:

```sh
wf knowledge rank
```

<details><summary>Full help</summary>

```text
Usage: wf knowledge rank [options] <files...>

Rank docs/solutions learnings relevant to these files

Options:
  --limit <n>  max hits
  -h, --help   display help for command
```

</details>

#### `wf knowledge stale`

List learnings not touched in --days

Usage: `wf knowledge stale [options]`

| Option | Meaning |
|---|---|
| `--days <n>` | age threshold in days |

Examples:

```sh
wf knowledge stale
```

<details><summary>Full help</summary>

```text
Usage: wf knowledge stale [options]

List learnings not touched in --days

Options:
  --days <n>  age threshold in days
  -h, --help  display help for command
```

</details>

## rca

### `wf rca`

Work on the cheap-model ladder, and the ladder's administration

Usage: `wf rca [options] [command]`

Examples:

```sh
wf rca
```

<details><summary>Full help</summary>

```text
Usage: wf rca [options] [command]

Work on the cheap-model ladder, and the ladder's administration

Options:
  -h, --help       display help for command

Commands:
  experiment <action>      Plan and compare Reader pipeline configurations
  capture [options] [file] Queue a screenshot for the landscape reader
  ask [options] [prompt]   Run one prompt on the cheap-model ladder; --batch,
                           --runbook, --stats, --savings
  stats [options]          The run-log summary of the ladder (ask --stats)
  plan [options] <slug>    Run docs/plans/<slug>/units.jsonl on git-leased
                           worktrees; --check, --status
  worker                   The git-state worker: check, status
  models [options]         The model table: what each subscription offers, its
                           price and job types; --test, --refresh
  ladder                   The ladder's administration: clear-cooldown
  sessions                 The sessions the rca service keeps: rm
  bearers                  The rca service's device bearers: mint, list, revoke
  status                   Inspect the local service, executor, and mappers
  start                    Start a local executor or mapper
  stop                     Stop the selected local service, executor, or mapper
  pair                     Mint a pairing code (service) or a T3 or Orca link
  traffic                  Follow live traffic from a local RCA process
  mcp                      Expose RCA turns to an MCP client over stdio
  login                    The agent CLIs' logins at the workspace host: start,
                           respond, complete, cancel, status, logout
```

</details>

### `wf rca status`

```text
Usage: wf rca status [--service | --exec | --serve <t3|orca|conductor>] [--pid <pid>]

Report local RCA processes for the current account. With no selector, report
the service, executor, and all three mappers under targets in one JSON object.
Select a target to filter the report by PID. Listening addresses appear when
lsof is available. The report also shows loaded RCA Local macOS launch agents.
```

### `wf rca stop`

```text
Usage: wf rca stop <--service | --exec | --serve <t3|orca|conductor>> [--pid <pid>]

Gracefully stop the selected local service, executor, or mapper. The command
requires exactly one target. Add --pid to stop a single instance. A selected
RCA Local macOS launch agent is unloaded to prevent an immediate restart.
```

### `wf rca start`

```text
Usage: wf rca start <--exec | --serve <t3|orca|conductor>> [options]

Start the selected executor or mapper in the foreground. Put the selector
first, followed by that program's serve options. Add --help after the selector
to see those options.
```

### `wf rca pair`

```text
Usage: wf rca pair --service
       wf rca pair --serve <t3|orca> [options]

--service mints a five-minute single-use code on the rca service; the device
redeems it at POST /agent/v1/pair/redeem for its own bearer.
--serve mints a pairing link through the selected T3 or Orca mapper. Put the
selector first, followed by that program's pairing options.
```

### `wf rca traffic`

```text
Usage: wf rca traffic <--serve t3|orca|conductor | --exec | --service> --traffic-dir <dir>

Follow live traffic over a Unix socket in an owner-only directory. Start T3,
Orca, Conductor or the executor with --traffic-dir <dir>. For the RCA
service, set RCA_TRAFFIC_DIR=<dir> when starting rca-service. Choose a new
directory for each process. One reader can follow each socket at a time.

The JSONL stream starts with ready. Traffic rows carry atMs, connection,
local and peer addresses, protocol, direction, bytes, part, last, and either
text or base64. T3, Orca and the executor expose HTTP bytes and WebSocket
message payloads. Orca payloads retain the app's end-to-end encryption.
Conductor, the first-party gateway and the RCA service expose raw TCP bytes,
including HTTP and WebSocket framing. For the executor, incoming tool calls
are requests and their outbound results are responses. A gap row reports
dropped records if the reader falls behind.

Traffic is available only while a reader is attached. The server stores no
capture. Raw payloads can contain credentials and private content.
```

### `wf rca service`

```text
Usage: wf rca service <status|stop> [--pid <pid>]

Inspect or stop the RCA service on this host.
```

### `wf rca service status`

```text
Usage: wf rca service status [--pid <pid>]

Report local rca-service processes owned by the current account. The JSON
includes whether a process is active, each PID, listening addresses when lsof
is available, and whether the known macOS launch agent is loaded.
Exit 0 for an empty or populated report.
```

### `wf rca service stop`

```text
Usage: wf rca service stop [--pid <pid>]

Request graceful shutdown of local rca-service processes owned by the current
account and wait up to 15 seconds for exit. Unload the known macOS launch agent
when selected. Use --pid to stop one instance.
Exit 0 when the selected processes are gone, including if none were running.
Exit 1 if shutdown is incomplete.
```

### `wf rca capture`

Send a screenshot to the selected RCA problem, or start a new one.

Usage: `wf rca capture --url <ws://host:port> [options] [file]`

| Option | Meaning |
|---|---|
| `--new` | start another problem |
| `--at <answer>` | target one answer for this capture only |
| `--flush` | submit saved captures in order |
| `--watch` | deliver queued captures on reconnect |

Examples:

```sh
wf rca capture --url ws://127.0.0.1:8787 --new screenshot.png
wf rca capture --url ws://127.0.0.1:8787 --cmla-fixture --ax document.json view.png
```

<details><summary>Full help</summary>

```text
Usage: wf rca capture --url <ws://host:port> [options] [file]

Send a PNG, JPEG or WebP screenshot to the selected RCA problem. The first
capture starts a problem. Later captures revise the same question. Call this
command from a desktop shortcut with the screenshot path as its argument.
Use loopback or the private tailnet and a paired device bearer.

Options:
  --cmla-fixture         Use the macOS debug sender once with a loopback ws:// origin
  --ax <document>        CMLA AX JSON for --cmla-fixture, alone or with a PNG
  --new                  Start another problem
  --at <answer>          Target one answer for this capture only
  --secret-env <name>    Environment variable holding the bearer (RCA_BEARER)
  --directory <path>     Private queue directory for this endpoint
  --flush                Submit saved captures in order
  --watch                Keep the shared destination current and deliver queued
                         captures automatically on reconnect
  -h, --help             display help for command

Run one watcher for automatic reconnect. Keep the queue directory on this
device. It contains original screenshots until RCA acknowledges receipt.

Build the test client with clis/cmla/build.sh --fixture in a trusted checkout.
The fixture path takes a PNG, --ax, or both. It never uses the window, keychain
or offline queue. Only --new, --url and --secret-env apply to this path.
```

</details>

### `wf rca ask`

Run one prompt on the cheap-model ladder (rca): an argument, --prompt, --prompt-file, or - for stdin.

Usage: `wf rca ask [options] [prompt]`

| Option | Meaning |
|---|---|
| `--stats` | ok rate, p50 and cost per shape, tier, model and pool |
| `--savings` | what delegation saved |
| `--batch` | run a prompt template over a glob |
| `--runbook` | run a runbook |

Examples:

```sh
wf rca ask --runbook persistent-session-services
wf rca ask and the Anthropic credential policy
wf rca ask --savings
```

<details><summary>Full help</summary>

```text
Usage: wf rca ask [options] [prompt]

Run one prompt on the cheap-model ladder (rca): an argument, --prompt,
--prompt-file, or - for stdin.

Options:
  --stats           ok rate, p50 and cost per shape, tier, model and pool
  --savings         what delegation saved
  --batch           run a prompt template over a glob
  --runbook         run a runbook
  -h, --help        display help for command
```

</details>

### `wf rca stats`

The run-log summary of the cheap-model ladder (the same as `wf rca ask --stats`)

Usage: `wf rca stats [options]`

Examples:

```sh
wf rca stats --json
```

<details><summary>Full help</summary>

```text
Usage: wf rca stats [options]

The run-log summary of the cheap-model ladder: okRate, p50 and cost per shape,
tier, model and pool (the same as `wf rca ask --stats`)

Options:
  --json      output machine-readable JSON lines
  -h, --help  display help for command
```

</details>

### `wf rca plan`

Run docs/plans/<slug>/units.jsonl on git-leased worktrees (the git-state worker); --check only validates the plan, --status shows each unit.

Usage: `wf rca plan [options] <slug>`

| Option | Meaning |
|---|---|
| `--check` | validate units.jsonl and print the dependency order, dispatch nothing |
| `--status` | plan status per unit (done&#124;leased&#124;failed&#124;blocked&#124;runnable) from git refs |
| `--max <n>` | max units in flight |
| `--site <site>` | sandbox&#124;vm (default: "sandbox") |
| `--land-ref <ref>` | branch units land on (default: "dev") |
| `--once` | take one unit, then exit |
| `--worktree-dir <dir>` | worktree root, outside the repo |

Examples:

```sh
wf rca plan --check device-lab
wf rca plan --site sandbox
wf rca plan vm-puppeteer
```

<details><summary>Full help</summary>

```text
Usage: wf rca plan [options] <slug>

Run docs/plans/<slug>/units.jsonl on git-leased worktrees (the git-state
worker); --check only validates the plan, --status shows each unit.

Options:
  --check               validate units.jsonl and print the dependency order,
                        dispatch nothing
  --status              plan status per unit
                        (done|leased|failed|blocked|runnable) from git refs
  --max <n>             max units in flight
  --site <site>         sandbox|vm (default: "sandbox")
  --land-ref <ref>      branch units land on (default: "dev")
  --once                take one unit, then exit
  --worktree-dir <dir>  worktree root, outside the repo
  -h, --help            display help for command
```

</details>

### `wf rca models`

The model table: every model of every subscription with its price and the job types it may work on

Usage: `wf rca models [options]`

Examples:

```sh
wf rca models
wf rca models --job judge:vision
wf rca models --test minimax/MiniMax-M3 --missing
```

<details><summary>Full help</summary>

```text
Usage: wf rca models [--job <type>] [--refresh]
       wf rca models --test <model> [--job <type>] [--missing] [--jobs <n>]

Prints the model table of the rca service: every model of every subscription,
in the order a ladder tries them (flat rate first, then the cheaper one), with
what it can take in, its list price in dollars per million tokens and the job
types it is qualified for. Nothing in it is written by hand but the list of
subscriptions: each says itself which models it offers, and models.dev has the
facts. The answer is kept for a day.

With --test, runs the entry tests on a model and records which job types it may
work on. A model is put into the ladder of a job type once it has passed each
case of it (libraries/rca-core/plugins/ladder/data/entry-tests/<job type>/
<case>/). A case is one run on the rca service, pinned to the model, with files
it is sent and a check it is not sent; the check runs here with node on what
came back.

Options:
  --job <type>     only the models that may work on this job type, or with
                   --test only its cases (repeatable), one of
                   implementer:unit, implementer:contract, implementer:flow,
                   implementer:integration, implementer:e2e, implementer:visual,
                   judge:text, judge:vision, document, runbook
  --refresh        ask the subscriptions and the catalogue now
  --test <model>   the model, as <provider>/<model> (repeatable)
  --missing        leave out the job types the record has a result for
  --jobs <n>       how many cases run at once (default 6; the service's one
                   opencode server stops answering at about ten)
  -h, --help       display help for command

Output: one JSON object {ok, askedAt, models, misses}; a source in misses did
not answer, and what it said last stands in for it. A model that is not
automatic runs only when a caller names it.

With --test: {ok, record, results, unanswered}. As each job type ends, its
result is written to the record (libraries/rca-core/plugins/ladder/data/
entry-results.json), which is committed and released with the ladder. Each
finished case is a line on stderr; a failed one names the folder its check ran
in, which is kept. A job type with a case that got no answer (a capped
subscription, a login that ended) keeps what was recorded before; ok is then
false and unanswered says why. The runs are in `wf rca stats` under the shape
entry:<job type>.
```

</details>

### `wf rca experiment`

Plan, replay, score and run Reader experiments

Usage: `wf rca experiment <command>`

Examples:

```sh
wf rca experiment plan
wf rca experiment history
```

<details><summary>Full help</summary>

```text
Usage: wf rca experiment plan [file.json]

Resolve a Reader experiment with the versioned prompt registry in
backend/remote-chat-agent/service-core/experiments. Defaults to screen.json.
Print one JSON manifest including stage settings and estimated work.
Planning never opens a provider session.

  smoke <hybrid.json> <answer.txt> <private-directory>
  timing <hybrid.json> <answer.txt> <private-directory>

Replay recorded Reader material through the local RCA debug host. Smoke
exercises all five graphs. Timing checks a virtual 90-second answer,
stall and cancellation. Both use recorded responses only.

  budget-check <private-directory>
  reuse <hybrid.json> <answer.txt> <private-directory>

Test SQLite admission and restart with a simulated subscription. Reuse
changes only the explanation guidance in a recorded three-stage trial.
Each creates an isolated fixture directory. Neither starts a provider.

  history

Score archived Reader evidence. A null result is unmeasured. No model
calls, untrusted code execution or access to private captures are needed.

  dashboard <published-reader-catalog> [study [--include-answers]]

Create experiments.json for trends.html#experiments. Resolves Reader
invocations by ID. Keep private request files on loopback only.
For a private catalog, --include-answers adds generated explanations,
Python, review feedback and the matching prompt revision instructions.
It excludes capture sources and raw request bodies.

  decision-check <private-directory>
  rollback <study-directory>

Exercise automatic promotion and retention in an isolated study with
zero inference. Rollback restores the prior selection in a study.

  prepare <study> <inputs>
  screen <study> pilot|all|finalists
  results <study>
  replay <study> <receipt> <new-home>
  review <study> <workers-revision-receipt> <frames>

Prepare pins hybrid captures, CLI support, stage settings and estimates.
Screen and review use live calls in one exploration ledger. Pilot admits
the first pair, all resumes the screen and finalists adds revisions and
independent repetitions. Results runs local macOS sandbox checks.
Replay writes an isolated RCA home. For review put answer.png and
review-answer-fullscreen.png under <frames>/<receipt>/ for both steps.
Keep the study private. Never serve that directory.

  optimize <study> plan|run|judge <frames>|decide

Plan previews the registered comparison. Run schedules matched fresh
generations. Judge uses paired rendered screenshots. Decide applies
the declared checks once and stores the outcome. Run and judge share
one routine allowance. Use results to inspect it without fresh calls.

  regression [answers.json]

Replay the versioned Python holdout under the local macOS sandbox.
With no arguments, verify references and mutation controls. An optional
JSON object maps every held-out ID to Python source. Check passed for
the verdict. No access to providers or the study directory is needed.

  teach <study> plan|run|judge <frames>

Compare two Sonnet prompts and Sol standard versus Fast on the same
two hybrid inputs. Run admits at most eight generations. Judge takes
four paired reviews of the compact and expanded screenshots, using
the same receipt directories as review. Both share the teaching cap
of 12 in the existing study. Plan and results require no inference.

  refine <study> plan|run|judge <frames>
  diagram <study> plan|run|judge <frames>|rerender <frames>

Reproduce the Water explanation failure and compare prompt versions.
Refine pairs the original with a pictogram on Sonnet and Sol Fast
(four answers and two reviews). Diagram pairs the original with a
Reader-drawn basin on Sol Fast (two answers and one review). Each
uses fresh matched inputs and the same independent visual rubric.
Rerender admits one separate visual review of the same two answers
after a Reader change. Original prompt scores remain unchanged.

  investigate <study> [design] plan|run|judge <frames>

Test the current Reader instructions on the retained teaching inputs.
The first run pins the new prompt hashes separately. Seven generations
and five paired reviews cover Water, Oranges and both Workers steps.
Include the matched teaching controls in the frame directory. Control
scores stay with the original study. Plan makes no model calls.
For a design-only change use design before the action. Its separate
pin covers just the two Workers sequences and two paired reviews.
Use investigate <study> design rerender <frames> for two separate
layout reviews on those same answers. Keep the original frames.
```

</details>

### `wf rca sessions`

The sessions the rca service keeps for `wf rca ask`

Usage: `wf rca sessions [options] [command]`

Examples:

```sh
wf rca sessions
```

<details><summary>Full help</summary>

```text
Usage: wf rca sessions [options] [command]

The sessions the rca service keeps for `wf rca ask`

Options:
  -h, --help       display help for command

Commands:
  rm [options]     Drop every session a caller made
  help [command]   display help for command
```

</details>

### `wf rca sessions rm`

Drop every session a caller made

Usage: `wf rca sessions rm [options]`

Examples:

```sh
wf rca sessions rm --caller e2e-run-1
```

<details><summary>Full help</summary>

```text
Usage: wf rca sessions rm --caller <name>

Drops every session the caller `<name>` made on the rca service (the `--caller`
of `wf rca ask`): each is deleted from opencode, which gives its memory
back, and its kept directory is removed. A test that is done with its sessions
says so instead of leaving them to the service's expiry (three hours idle).

Prints one JSON line {dropped: n}; exit 0, 1 when the service refuses or cannot
be reached, 2 without --caller.

Options:
  --caller <name>  the caller whose sessions to drop (required)
  -h, --help       display help for command
```

</details>

### `wf rca bearers`

The device bearers of the rca service's agent API socket

Usage: `wf rca bearers [options] [command]`

Examples:

```sh
wf rca bearers
```

<details><summary>Full help</summary>

```text
Usage: wf rca bearers [options] [command]

The device bearers of the rca service's agent API socket

Options:
  -h, --help        display help for command

Commands:
  mint [options]    Mint a device bearer and print its token, once
  list              List the device bearers that were not revoked
  revoke <id>       Revoke a device bearer
  help [command]    display help for command
```

</details>

### `wf rca bearers mint`

Mint a device bearer and print its token, once

Usage: `wf rca bearers mint --label <name>`

Examples:

```sh
wf rca bearers mint --label t3
```

<details><summary>Full help</summary>

```text
Usage: wf rca bearers mint --label <name>

Mints a device bearer on the rca service and prints its token: the one credential
a mapper (wf t3 serve) or a phone opens the agent API socket (/agent/v1/socket)
with. The service secret opens that socket no longer; it only mints, lists and
revokes, and is read from CHAT_AGENT_API_SECRET in the environment. The token is
printed here and nowhere else: the service keeps a digest of it. Store it in the
vault under the key of the app that holds it (T3_RCA_BEARER for wf t3 serve).

Prints one JSON line {ok, id, label, createdAt, token, next}; exit 0, 1 when the
service refuses or cannot be reached ({ok: false, error, next}), 2 without --label.

Options:
  --label <name>  what the bearer is for, shown in the list (required)
  -h, --help      display help for command
```

</details>

### `wf rca bearers list`

List the device bearers that were not revoked

Usage: `wf rca bearers list`

Examples:

```sh
wf rca bearers list
```

<details><summary>Full help</summary>

```text
Usage: wf rca bearers list

Lists the device bearers of the rca service that were not revoked, oldest first:
their id, label and creation time, never a token.

Prints one JSON line {ok, bearers: [{id, label, createdAt}]}; exit 0, 1 when the
service refuses or cannot be reached ({ok: false, error, next}).

Options:
  -h, --help  display help for command
```

</details>

### `wf rca bearers revoke`

Revoke a device bearer

Usage: `wf rca bearers revoke <id>`

Examples:

```sh
wf rca bearers revoke bearer-1a2b3c4d5e6f
```

<details><summary>Full help</summary>

```text
Usage: wf rca bearers revoke <id>

Revokes the device bearer with that id (from `wf rca bearers list`): its token
opens the agent API socket no longer, from the next connection on. A socket that
is open stays open until it closes.

Prints one JSON line {ok, revoked: <id>}; exit 0, 1 when the service refuses, has
no such bearer or cannot be reached ({ok: false, error, status, next}).

Options:
  -h, --help  display help for command
```

</details>

### `wf rca mcp`

Start a stdio MCP server for one RCA service. Configure the MCP client to supply an environment variable containing a device bearer for that service.

Usage: `wf rca mcp --url <ws://host:port> --secret-env <name>`

Examples:

```sh
wf rca mcp --url ws://127.0.0.1:28787 --secret-env RCA_DEVICE_BEARER
```

<details><summary>Full help</summary>

```text
Usage: wf rca mcp --url <ws://host:port> --secret-env <name>

Start a stdio MCP server for one RCA service. Pass the name of an environment
variable containing one device bearer minted for that service. The endpoint must be on loopback or a private network.

Tools start a turn in an attached workspace, follow ordered text and tool output,
and interrupt a named turn. A client that supplies a progress token receives
live progress. Follow resumes its RCA subscription after a disconnected socket
and returns the completed assistant text and last event sequence.

Options:
  --url <address>    RCA service origin (ws://host:port)
  --secret-env <name>  Name of the environment variable holding the device bearer
  -h, --help          Display help
```

</details>

### `wf rca login`

The agent CLIs' own logins at the workspace host, over the rca service's agent socket

Usage: `wf rca login [options] [command]`

Examples:

```sh
wf rca login
```

<details><summary>Full help</summary>

```text
Usage: wf rca login [options] [command]

The agent CLIs' own logins (claude, codex, opencode) at the workspace host, run over the
rca service's agent socket: no SSH, no T3 or Orca needed

Options:
  -h, --help                      display help for command

Commands:
  start [options] <provider>      Start a provider's login and print its address and code
  respond <auth> <text>           Paste a code into a login that waits for one
  complete [options] <auth>       Wait until a login ends and print how
  cancel <auth>                   End a running login
  status                          List each provider and whether it is signed in
  logout <provider>               Sign a provider out
  help [command]                  display help for command
```

</details>

### `wf rca login start`

Start a provider's login and print its address and code

Usage: `wf rca login start [--method <name>] <provider>`

Examples:

```sh
wf rca login start codex
```

<details><summary>Full help</summary>

```text
Usage: wf rca login start [--method <name>] <provider>

Starts the provider's own login (claude, codex or opencode: claudeAgent, codex, opencode)
at the workspace host and prints {ok, result: {auth, status, url, code}} once its prompt
is printed. Open the url, enter the code (or `respond` with the pasted code), then
`complete <auth>`. The service secret (CHAT_AGENT_API_SECRET) mints a bearer for the call
and revokes it after; RCA_AGENT_BEARER reuses one. Exit 0, 1 on a refusal ({ok: false,
error, code, next}), 2 on a malformed line.

Options:
  --method <name>  device_code or paste, when the CLI offers both
  -h, --help       display help for command
```

</details>

### `wf rca login respond`

Paste a code into a login that waits for one

Usage: `wf rca login respond <auth> <text>`

Examples:

```sh
wf rca login respond auth-1 ABCD-1234
```

<details><summary>Full help</summary>

```text
Usage: wf rca login respond <auth> <text>

Sends the code a person pasted to a login that waits for one (a paste login), one line.
Prints {ok, result: {auth, status, ...}}.

Options:
  -h, --help  display help for command
```

</details>

### `wf rca login complete`

Wait until a login ends and print how

Usage: `wf rca login complete [--wait <seconds>] <auth>`

Examples:

```sh
wf rca login complete auth-1 --wait 120
```

<details><summary>Full help</summary>

```text
Usage: wf rca login complete [--wait <seconds>] <auth>

Waits until the login ends (succeeded, failed or cancelled) or the wait is over (300 s by
default, at most the service's cap) and prints its state; a login that succeeded left the
CLI signed in at the workspace host.

Options:
  --wait <seconds>  how long to wait (default 300)
  -h, --help        display help for command
```

</details>

### `wf rca login cancel`

End a running login

Usage: `wf rca login cancel <auth>`

Examples:

```sh
wf rca login cancel auth-1
```

<details><summary>Full help</summary>

```text
Usage: wf rca login cancel <auth>

Ends a running login. Prints {ok, result: {auth, status: "cancelled"}}.

Options:
  -h, --help  display help for command
```

</details>

### `wf rca login status`

List each provider and whether it is signed in

Usage: `wf rca login status`

Examples:

```sh
wf rca login status
```

<details><summary>Full help</summary>

```text
Usage: wf rca login status

Lists each provider with its status (signed_in, signed_out or authenticating), the login
methods its CLI offers and which one new turns use by default.

Options:
  -h, --help  display help for command
```

</details>

### `wf rca login logout`

Sign a provider out

Usage: `wf rca login logout <provider>`

Examples:

```sh
wf rca login logout codex
```

<details><summary>Full help</summary>

```text
Usage: wf rca login logout <provider>

Signs the provider out at the workspace host (its CLI's logout, then its credential file is
gone) and prints the provider's new status.

Options:
  -h, --help  display help for command
```

</details>

### `wf rca ladder`

The cheap-model ladder's administration

Usage: `wf rca ladder [options] [command]`

Examples:

```sh
wf rca ladder clear-cooldown minimax
```

<details><summary>Full help</summary>

```text
Usage: wf rca ladder [options] [command]

The cheap-model ladder's administration

Options:
  -h, --help       display help for command

Commands:
  clear-cooldown <pool>  Drop a pool from the cooldown list
  help [command]         display help for command
```

</details>

#### `wf rca ladder clear-cooldown`

Drop a pool from the cooldown list so the ladder tries it again

Usage: `wf rca ladder clear-cooldown [options] <pool>`

Examples:

```sh
wf rca ladder clear-cooldown
```

<details><summary>Full help</summary>

```text
Usage: wf rca ladder clear-cooldown [options] <pool>

Drop a pool from the cooldown list so the ladder tries it again

Options:
  -h, --help  display help for command
```

</details>

## mimic

### `wf mimic`

Characterization and differential testing against a pinned reference

Usage: `wf mimic [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf mimic [options] [command]

Characterization and differential testing against a pinned reference
(docs/plans/mimic/plan.md). `record` runs the reference through a driver over a
corpus and writes a cassette set: normalised interactions with machine-checked
provenance (the hash of the pin file, the rules and the corpus). `replay` feeds
the cassette's inputs to a candidate and diffs what it did; `diff` compares two
sets; `verify` checks a set is fresh and intact, offline; `crawl` derives the
reference's whole API and a request corpus from its pinned source; `stabilize` infers
the mask rules that make several recordings of one corpus equal; `remask` applies a
changed rules.json to a committed set and re-seals it; `import` and `export`
convert legacy CLI fixtures into an imported set and prove the conversion lossless.
`coverage` and `track` keep the phone apps' coverage tables (docs/plans/rca-parity/plan.md
section 5) and follow the pins of the real servers the sets are recorded from.
`proxy` observes the native T3 mobile app against the server it is configured
for: a loopback proxy that forwards every byte and writes the shape of what
crossed as an ordered, correlated JSONL. `proxy record` keeps what a replay needs
(credentials replaced by fixture values) as a cassette set, and `proxy replay`
answers an unmodified client from that set with the server stopped. `proxy check`
plays the set's client to a candidate server and names the first difference.

This is the separate binary wf-mimic: `wf mimic ...` runs `wf-mimic mimic ...`
in its place, found beside wf, else on PATH, so a change here rebuilds
wf-mimic and not wf.

A cassette set is a directory: cassette.json (header), interactions.jsonl (one
interaction per line), rules.json (mimic-rules/1), corpus.json (mimic-corpus/1),
mimic.toml (targets), allowlist.json (optional), raw/ (never committed). A
target is a driver that speaks mimic-driver/1: JSON lines over the stdio of a
child process. {"hello":true} answers {"hello":{"driver":{name,version,
protocol,toolchain_lock_hash?},"target_version"?,"coverage"}}; {"id","op"?,
"input"} answers {"id","steps":[{dir,channel?,kind,rid?,len?,payload}],
"effects":[{type,...}],"outcome":{status:"ok"|"error",code?,reference_accepts?}}
or {"id","error"}.

mimic.toml (paths relative to the file):
  rules = "rules.json"             corpus = "corpus.json"  (both default to the file beside mimic.toml)
  allowlist = "allowlist.json"     (optional; entries may carry "pin_hash")
  [reference]                      the pinned program a record runs
  driver = "stdio"                 command = ["node", "driver.mjs"]
  driver = "wire"                  a server observed through `wf mimic proxy record`: it names no command, and its
                                   pin stamps what was recorded through the proxy as recorded
  driver = "script"                the step interpreter plays the corpus's `script` cases itself (docs/solutions/testing/mimic-step-language.md):
  [reference.script]               target = "spawn" (the release the pin names, verified by sha256, started in a hermetic host)
                                   or "url" (addr = "127.0.0.1:7000", workspace = "/w", mint = ["cmd"] prints a credential)
                                   or "orca" (the phone's own client in a sidecar: sidecar = ["node", "cli.ts", "sidecar", "orca"],
                                   env_pass = ["ORCA_PAIRING_URI"] names the variables it gets, never a value);
                                   cache, cli_dir (default $MIMIC_CLI_DIR, else $T3_CLI_DIR), prelude = "prelude.json", session, ready_ms, settle_ms, first_answer_ms, quiet_cap_ms
  cwd, env, timeout_ms             name, version, commit
  pin = "pin.json"                 version_pointer = "/version", commit_pointer
  [candidate.<name>]               the program a replay runs (same keys)
  [diff]                           breaking_paths = [...], advertised_prefixes
                                   ignore_dirs = ["c2s"]  (steps the driver was given are not compared)
  [diff.fold]                      a stream's chunks count as one list per request:
                                   channel, tag, chunk, values, once, squash (see wf mimic diff)
  [record]                         batch, write_chunk, stability_pct (the flags of wf mimic record)
  [proxy.replay]                   ignore_keys = ["key", ...]: keys `wf mimic proxy replay` does not compare
  live_when_named = "why"          in [reference]: `verify --all --live` skips it, `verify <set> --live` runs it
  [record]                         allow_nondeterministic (default false), args: what `wf mimic capture record`
                                   adds to the record call of the set
  [provision] / provision_file     how a runner installs the reference (wf mimic capture --help); the
                                   VM runs it for a [record <set>] commit marker (`wf ci plan mimic --help`)

Every verb prints one JSON object on stdout with "schema": "mimic-<verb>/1",
"ok", "warnings" and "next" (the one command to run next), never prompts, and
exits 0 clean, 1 findings, 2 usage or environment error (then also "error" and
"evidence").

Options:
  -h, --help                  display help for command

Commands:
  record [options] <set>      Run the reference over the corpus and write the set
  replay [options] <set>      Run the cassette's inputs against a candidate and diff
  diff [options] <a> <b>      Diff two cassette sets
  verify [options] [set...]   Check sets are fresh and intact (offline)
  scan-release [options]      Scan a shipped server for RPC operations and compare them with recordings
  coverage [options]          Scan the pinned reference and write, or check, the app's method list and coverage table
  track <verb> [options]      Is the pinned reference the newest release of the real server: check, bump, plan, report
  capture [options] <record|replay> <set>  Provision a set's reference, then run its chunked record or replay and diff table
  scan [options] <dir...>     Scan a real-agent run's output for the exact values of its credentials
  exec [options] -- <command...>  Run a command with the real agent CLIs' credentials, then scan its output
  fetch [options] <run-id|latest>  Download a published run into this checkout
  import [options] <format> <legacy-dir>  Convert legacy CLI fixtures into an imported set
  export [options] <format> <set>  Rebuild the legacy files of an imported set and check their hashes
  electron conductor prepare <fixture-dir>  Prepare a private copy of pinned Conductor Desktop
  electron conductor run <mode> <fixture-dir> <script.lua>  Drive the fixture through the browser harness
  proxy [options] --upstream <url> --out <file>  Observe the native T3 mobile app against its own server
  status [--state-dir <dir>]     Show running jobs, listeners, connections, recent traffic, and saved gateways
  stop [--pid <pid>]             Shut down Mimic proxies for the current account
  setup [--service <name>]        Install both macOS proxy helpers with one administrator authorization
  proxy setup [--service <name>]  Install the scoped macOS managed simulator proxy helper
  proxy record [options] --set <dir> --upstream <url>  Record a client against its server as a replayable cassette set
  proxy replay [options] <set>  Answer an unmodified client from a cassette set, with no server
  proxy gateway [options]  Keep one phone proxy endpoint across capture runs
  proxy mode <record|replay|pass-through>  Select the gateway route for new connections
  proxy restore [options]  Recover device settings after an interrupted Mimic run
  proxy check [options] <set> --addr <host:port>  Check a server against what a recorded client and its reference said
  help [command]              display help for command
```

</details>

### `wf mimic status`

```text
Usage: wf mimic status [--state-dir <dir>]

Report live Mimic jobs, their process owner, listen addresses, open TCP sockets,
and last event on their readable activity traces. A listening proxy is ready
to accept traffic; a connected proxy has an open TCP socket. Trace activity
is independent and may be absent, even while a proxy is running.

Include saved phone gateways even when stopped, and effective macOS system
proxy settings when available. This reads the Mac or Linux host only; it does
not inspect a phone's Wi-Fi settings or change any routes. Install lsof to
include socket evidence.

Options:
  --state-dir <dir>  look here for saved gateways (default: wf-mimic under XDG_STATE_HOME or ~/.local/state)

Output (schema mimic-status/1):
  {schema, ok, checkedAtMs, jobs, savedGateways, macSystemProxy, warnings, next}
Exit 0 report read, including when no jobs are running. Exit 2 if the OS process
table cannot be read.
```

### `wf mimic stop`

```text
Usage: wf mimic stop [--pid <pid>]

Stop the current account's Mimic gateway, recorder, replay and observer
processes. Stop gateways first, unload loaded Mimic macOS launch agents,
and let each proxy finish its own cleanup. Wait up to 30 seconds per phase
for process exit. Report jobs that remain. Safe to repeat on an idle host.

On a physical phone using a fixed gateway, turn off its manual Wi-Fi proxy
to resume direct access after shutdown. Saved recordings and manually
installed phone certificates remain available.

Options:
  --pid <pid>  stop just this Mimic proxy and its launch agent, if any

Output (schema mimic-stop/1):
  {schema, ok, stopped, unloadedServices, remaining, remainingServices, errors, warnings, next}
Exit 0 when selected proxies are down. Exit 1 for an incomplete shutdown.
Exit 2 if the command cannot read the process or service table.
```

### `wf mimic record`

Run the [reference] of <set>/mimic.toml over every case of its corpus, twice, and

Usage: `wf mimic record [options] <set>`

<details><summary>Full help</summary>

```text
Usage: wf mimic record [options] <set>

Run the [reference] of <set>/mimic.toml over every case of its corpus, twice (a
big set: once, and a sample twice, --stability), and write the set: the masked first run is the cassette, kind "recorded", with the
pin hash, driver, rules hash, corpus hash and seed. If the two runs of any case
differ after masking nothing is written (exit 1): mask what varies with a rule in
rules.json, or record it flagged with --allow-nondeterministic. A reference with
no pin cannot be recorded (exit 2), unless --stand-in says the target is a double.

Options:
  --target <file>             mimic.toml to use (default <set>/mimic.toml)
  --seed <n>                  replace the corpus seed
  --recorded-on <where>       vm, sandbox or owner-paired (provenance, informational)
  --source <text>             a note for the provenance
  --stand-in <what>           the reference command runs a double (a scripted host), not the pinned
                              reference: the set is kind "authored", claims no pin hash, notes
                              <what> in its source, and so can never serve a parity row
  --keep-raw                  also write raw/capture.jsonl, the un-normalised first run
  --allow-nondeterministic    write the set with the unstable cases tagged "nondeterministic"
  --stability <pct>           run only this percent of the cases twice, the stability study (default 100,
                              or [record] stability_pct): chosen by a hash of seed and case id
  --batch <n>                 send n state-free cases at once (the driver answers them concurrently,
                              MIMIC_DRIVER_CONCURRENCY=n; default 1, or [record] batch)
  --write-chunk <n>           cases tagged "state:write" run after the others, n to a state of the
                              reference, which is reset between chunks; "state:fresh" cases get a
                              reset of their own (default: one state, or [record] write_chunk)
  --chunk <n>                 stop at the first chunk boundary after n newly recorded cases (ok, done
                              false, next); the progress is saved under <set>/raw/checkpoint (never committed)
  --max-minutes <n>           stop cleanly after n minutes (a decimal is fine) at the first batch boundary, with
                              the checkpoint written, and print complete false; a killed call loses at most its
                              current batch. Every call records at least one batch, so repeated calls finish
  --resume                    carry on from the checkpoint of an interrupted, chunked or timed recording; a
                              checkpoint of another corpus, rules, seed or batching refuses (exit 2): --fresh
  --fresh                     drop the checkpoint and record from the start
  -h, --help                  display help for command

Output (schema mimic-record/1):
  {schema, ok, done, complete, set, interactions, provenance: {kind, target: {name, version?,
  commit?, pin_file?, pin_hash}, driver, tool, seed, rules_hash, corpus_hash,
  recorded_at}, nondeterministic: [ids], wrote: [paths], evidence?: {raw},
  warnings, next}
  while a chunked or timed recording is unfinished: {schema, ok: true, done: false, complete: false, set, recorded,
  total, remaining, checkpoint, wrote: [], warnings, next}
```

</details>

### `wf mimic replay`

Feed the inputs of the cassette to a [candidate] of the set's mimic.toml, mask

Usage: `wf mimic replay [options] <set>`

<details><summary>Full help</summary>

```text
Usage: wf mimic replay [options] <set>

Feed the inputs of the cassette to a [candidate] of the set's mimic.toml, mask
what it did with the set's rules and diff it with what was recorded, under the
allowlist. A divergence the allowlist covers counts for nothing and is reported
with its reason; an entry bound to another pin (pin_hash) has expired. A driver
failure on one interaction is that interaction's breaking result.

A set whose corpus has a `property` generator stores each generated case with a ladder of smaller inputs of the same shape (ids
<case>.shrink.<n>, tagged shrink-of:<case>). When a property case fails, `shrunk` names for it the smallest stored input of the ladder
that still fails (`minimal`, its `input`), so the report carries the minimal case.

Severity: breaking (a missing key, a changed type or length, a changed status),
drift (an extra key, a changed value), none. Exit 0 only for none.

Options:
  --target <file>             mimic.toml to use (default <set>/mimic.toml)
  --candidate <name>          the [candidate.<name>] to run (default: the only one)
  --only <id,...>             replay these interactions only
  --rows <prefix,...>         replay the interactions of the rows that start with a prefix (rpc:git.,http:voice.): a milestone's slice;
                              with --only, the ids of both; "chosen" in the output says how many
  --gaps check|write          compare the differences with the set's known-gaps.json (check: a difference not listed, or a listed gap that no
                              longer differs as listed, fails) or write them there (write: the chosen interactions' groups are replaced,
                              the others kept); only the chosen interactions (--rows, --only) are compared. "gaps" holds the result
  --allowlist <file>          replace the allowlist of mimic.toml
  --addr <host:port>          a `target = "url"` candidate: the server to play against, when it is started by the caller and has no
                              fixed address (mimic.toml needs no addr then)
  --workspace <path>          the server's workspace folder, as seen by the server (masked in steps)
  --mint "<command> <arg>..." the command that prints one credential per pairing, split on spaces (its JSON `credential`, `token`, `code`
                              or plain output is used)
  --cli-dir <dir>             the directory of scripted agent CLIs the server's PATH starts first (a `target = "url"` candidate): a case's
                              `cli.script` step writes the turns of its agent CLI there
  --suite <name>              write $WF_TEST_OUTPUT_DIR/<name>/report.json and
                              trace.json (method-trace/1 with each call's row and diff, its wall-clock window startMs/endMs, and
                              its test's cassette kind; a session's own setup runs before the first window opens)
  -h, --help                  display help for command

Output (schema mimic-replay/1):
  {schema, ok, set, candidate, severity: none|drift|breaking, summary: {total,
  clean, allowlisted, drift, breaking}, results: [non-clean interactions: {id,
  row?, severity, label, diffs: [{path, kind: missing|extra|changed|kind,
  severity, expected?, actual?, allowlisted?: {group, path, reason, phase}}],
  error?}], shrunk: [{case, minimal, input}], evidence_rows, unused_allowlist, evidence: {report, trace},
  warnings, next}
```

</details>

### `wf mimic diff`

Diff two cassette sets by interaction id: the reference before and after a pin

Usage: `wf mimic diff [options] <a> <b>`

<details><summary>Full help</summary>

```text
Usage: wf mimic diff [options] <a> <b>

Diff two cassette sets by interaction id: the reference before and after a pin
bump, or the reference and a candidate-recorded set. An id only <a> has is
breaking, an id only <b> has is drift. The rules, diff options and allowlist are
those of <a>/mimic.toml when it exists; a mimic.toml that exists but does not
load fails the diff (exit 2) instead of being ignored.

The diff options of mimic.toml [diff] shape what is compared (replay uses them
too): breaking_paths (a changed scalar there is breaking, not drift),
advertised_prefixes (a changed boolean under one is reported, never failing),
ignore_dirs (steps of those directions, e.g. "c2s", are what the driver was
given and are not compared) and [diff.fold] for a stream whose reference splits
values into chunks as it likes: the chunks of one address (channel, direction,
request id) count as one list of their `values`, a value whose `once` pointer
holds the given string counts the first time only, and each `squash` pointer's
array counts a run of equal elements once. Both sides are folded the same way.

Options:
  --allowlist <file>          replace the allowlist
  -h, --help                  display help for command

Output (schema mimic-diff/1):
  {schema, ok, a, b, severity, summary, results (as in replay), unused_allowlist,
  warnings, next}
```

</details>

### `wf mimic crawl`

Derive a reference's whole API from its pinned source, never from a hand-written

Usage: `wf mimic crawl [options] [dir...]`

<details><summary>Full help</summary>

```text
Usage: wf mimic crawl [options] [dir...]

Derive a reference's whole API from its pinned source, never from a hand-written
list. <dir>/crawl.toml names a crawl command (the driver's `crawl <app>`, which reads
the pinned tree: the contract schemas, the method registry, the call sites of the
mobile app and of the CLI, the CLI's own command specs) and writes beside it:
  inventory.json   every endpoint: id, kind, transport, who uses it (mobile, cli,
                   internal), the sources that showed it, how its input was derived,
                   the CLI commands, and the endpoint classes the crawl cannot see
                   (each with the source that would show them)
  corpus.json      mimic-corpus/1: per endpoint a valid, boundary and invalid input
                   derived from its payload schema (tag class:<valid|boundary|invalid|empty>)
  coverage.json    mimic-coverage/1: what became of each endpoint, case or skipped with why
`wf mimic record` then runs corpus.json against the real server.

The completeness guard fails (exit 1, nothing written) when the pinned source's own
listing (the committed catalog, written by `wf mimic coverage`) names an endpoint the
crawl lacks ("lags-source"), an endpoint has no case and no skip reason ("uncovered"),
a schema-derived endpoint lacks a valid or an invalid case ("missing-class"), a case names
no endpoint, the inventory's class counts differ from the cases, or the crawl was made
at another commit than the pin file names ("stale-pin").

crawl.toml (paths relative to the file):
  app = "t3"                         command = ["node", "src/cli.ts", "crawl", "t3"]
  cwd = "../../../tooling/mimic-drivers"    env = { KEY = "value" }  (the child also inherits the environment:
                                     MIMIC_T3_ROOT and MIMIC_ORCA_ROOT point at the reference trees)
  catalog = "<app>-methods.json"     pin = "<pin file>"    commit_pointer = "/commit"

Options:
  --all                       every crawl directory under --root (one with a crawl.toml)
  --root <dir>                where --all looks (default the git top level)
  --check                     offline: re-run the guard over the committed files and prove
                              coverage.json and inventory.json are what inventory and corpus
                              derive; needs no reference tree
  --fresh                     with --check, also crawl again and require the committed files
                              to be byte-equal (needs the reference trees)
  -h, --help                  display help for command

Output (schema mimic-crawl/1):
  {schema, ok, sets: [{dir, app, ok, mode: crawl|check|check-fresh, summary: {app, pin,
  endpoints, by_kind, by_user, by_source, by_input, by_class, cases, skipped, streaming,
  cli_commands, sources: [{name, available, found, note?}], blind: [{class,
  missing_source, detail}]}, problems: [{code, id, detail}], warnings, changed, wrote, next,
  error?}], warnings, next}
```

</details>

### `wf mimic stabilize`

Make recordings of one corpus agree. Each <recording> is a set written by

Usage: `wf mimic stabilize [options] <recording> <recording>...`

<details><summary>Full help</summary>

```text
Usage: wf mimic stabilize [options] <recording> <recording>...

Make recordings of one corpus agree. Each <recording> is a set written by
`wf mimic record --allow-nondeterministic` against the same corpus (two or three
consecutive recordings; a copy of the set directory per run). The cases present in
all of them are compared after the first recording's rules; for each that differs:
  - a value that differs but keeps its shape (a hex or base64 id, a port, a hash, an
    ISO timestamp, a cookie name with a port and a hash, a uuid) proposes a `token`
    rule with the regex of that shape, unless a stable answer of the corpus also
    matches it: then the rule is a `pointer` rule scoped to that interaction, so a
    stable answer is never masked
  - a number under a key that differed in every recording proposes `volatile-number`
    for the key; a short number or word that differs is never masked (cause short-value)
  - the same frames of a stream in another interleaving propose `canonical-order`
    (the server-to-client steps of a channel ordered by the request they answer)
  - what no rule can honestly hide stays unstable with a cause: text-change,
    array-length, key-set, type-change, short-value, volatile
The proposals are applied and the comparison repeated until no new rule appears.

Options:
  --allowlist <file>   stability-allowlist.json (default <first recording>/stability-allowlist.json):
                       {schema: "mimic-stability-allowlist/1", entries: [{id, cause, reason}]};
                       every unstable id must be listed with the cause it still has and a reason,
                       and a listed id that is stable now is stale
  --min-pct <n>        the share of compared cases that must agree after the rules (default 99)
  --write              apply the rules to the first recording: rules.json gains the proposed
                       rules, its interactions are masked by them, the `nondeterministic` tag
                       follows what is still unstable, and <set>/stability.json is written
  --report <file>      where --write puts the report (default <first recording>/stability.json)
  -h, --help           display help for command

Output (schema mimic-stability/1):
  {schema, ok, runs: [set names], compared, unobserved: [ids missing from a run],
   stable_before, stable_after, stable_pct, min_pct, causes: {cause: count},
   proposals: [{rule: <mimic-rules/1 rule>, why, scope: "global"|<interaction id>, seen_in}],
   unstable: [{id, row, cause, reason, samples: [{pointer, cause, a, b}]}],
   accounting: {allowlisted, unlisted, stale, wrong_cause}, wrote: [paths], warnings, next}
Exit 0 when the accounting is clean and stable_pct reaches --min-pct, 1 otherwise, 2 on usage.
```

</details>

### `wf mimic remask`

Apply the current rules.json of a set to its committed interactions and re-seal its

Usage: `wf mimic remask [options] <set>`

<details><summary>Full help</summary>

```text
Usage: wf mimic remask [options] <set>

Apply the current rules.json of a set to its committed interactions and re-seal its
rules hash. A rules change makes every committed set stale (`wf mimic verify`, and the
pre-commit hook that runs it, fail on rules_hash); this is the offline way to land new
masks together with the set they were written for, until the next record replaces it.
Masking a masked value again changes nothing but what a new rule reaches, a `pointer`
rule only touches a pointer the interaction has, and the tags, the stability allowlist,
the corpus and the provenance (but the rules hash) are kept. Nothing is recorded or run.

Options:
  -h, --help           display help for command

Output (schema mimic-remask/1):
  {schema, ok, set, rules_hash: {before, after}, changed: [interaction ids whose
   masked text differs], warnings, next}
Exit 0, 2 on an unreadable set or invalid rules.
```

</details>

### `wf mimic verify`

Freshness and integrity of cassette sets. Offline by default: the cassette's

Usage: `wf mimic verify [options] [set...]`

<details><summary>Full help</summary>

```text
Usage: wf mimic verify [options] [set...]
       wf mimic verify --fixtures <dir> [--rules <file>] [--files]

Freshness and integrity of cassette sets. Offline by default: the cassette's
content hash and count, the provenance its kind must carry (a recorded set names
a pin hash, a version or commit and a driver; an authored one claims no pin), and
the pin file, rules file and expanded corpus of mimic.toml against the hashes the
cassette recorded ("ok", "stale" or "missing" each). A set whose mimic.toml is
gone is checked for integrity only, with a warning; one that exists but does not
load (bad TOML, unknown key) is a failed set with its error. Every interaction tagged
`nondeterministic` must be listed in <set>/stability-allowlist.json with its cause and a
reason, and every entry must name one (`wf mimic stabilize`): a problem otherwise.

Options:
  --all                       every set under --root (a directory with mimic.toml and cassette.json)
  --root <dir>                where --all looks (default the git top level)
  --fixtures <dir>            provenance scan of a fixture tree instead of sets (see below)
  --rules <file>              the classification rules of --fixtures (default <dir>/fixture-provenance.json)
  --files                     with --fixtures, also list every file with its kind, rule and exchange counts
  --live                      also re-record the reference into memory and diff with the
                              committed cassette (needs the reference; never cached); with
                              --all a set whose [reference] says live_when_named is skipped
                              (live.skipped names why), a named set always runs
  -h, --help                  display help for command

Output (schema mimic-verify/1):
  {schema, ok, sets: [{set, dir, ok, kind, interactions, checks: [{name: pin_hash|
  rules_hash|corpus_hash, status, recorded?, current?}], problems: [{field,
  message}], live?: {ok, severity, summary, results, nondeterministic} | {ok, skipped}, warnings,
  error?}], warnings, next}

Provenance scan (--fixtures <dir>, offline, exit 0 clean, 1 a file is unclassified, 2 usage):
every file under the rules file's "include" globs is classified by the first rule whose
"match" glob fits its path relative to <dir> (`*` and `?` stay in a segment, `**` spans
segments). kind: authored (our own contract), mirrors-reference (a claimed copy of
reference behaviour, to be re-recorded as a recorded cassette; the rule names the
parity "row") or cli (output of a real CLI, an X3 cassette). Every rule has a "reason".
A file no rule fits is a finding; a rule that fits no file is a warning.
Rules file (schema mimic-fixture-rules/1): {schema, include: [glob], rules: [{match,
kind, reason, row?}]}.
Output (schema mimic-fixtures/1): {ok, dir, rules, total: {files, authored,
mirrors_reference, cli, unclassified, with_volatile, exchanges}, groups: {<first path
segment>: <same counts>}, unclassified: [path], unused_rules: [glob], files?: [{path,
kind, rule, exchanges, volatile_pointers}], warnings, next}
```

</details>

### `wf mimic import`

Convert legacy CLI fixtures into a cassette set of kind "imported" (honest

Usage: `wf mimic import [options] <format> <legacy-dir>`

<details><summary>Full help</summary>

```text
Usage: wf mimic import [options] <format> <legacy-dir>

Convert legacy CLI fixtures into a cassette set of kind "imported" (honest
provenance: nothing here runs claude, codex, opencode, gh or glab, and a legacy
recording that claims "recorded" is refused). Formats: exec-recording
(<legacy-dir> holds recordings.json and recordings/*.jsonl), exec-hosted
(<legacy-dir> holds the hosted_*.json fixtures) and t3-golden (<legacy-dir>
holds the <scenario>.jsonl goldens of tooling/t3-conformance recorded from the
pinned T3 server; the pairing, token exchange and socket scenarios become one
"session" interaction whose input is the client's side as a driver script, the
variant ordering file a permutation of it tagged "variant:order", the timing of
each line is dropped). Each legacy file's canonical sha256 (sorted keys,
minified; the exact bytes for a .jsonl, without `t` for a t3-golden line) goes
into provenance.imported_from, so `wf mimic export` can show the conversion lost
nothing. A mimic.toml without a [reference] is written beside the set; for
t3-golden the set also gets the allowlist (copied verbatim), the T3 rules, the
differ's T3 settings and the pinned server as the [reference] of `verify --live`.

Options:
  --out <set dir>             where the set is written (required)
  --root <dir>                the paths recorded in imported_from are relative to it
                              (default the git top level)
  --allowlist <file>          t3-golden: the allowlist (default <legacy-dir>/../../allowlist.json)
  --pin <file>                t3-golden: the pin file (default <legacy-dir>/../../t3-pin.json)
  -h, --help                  display help for command

Output (schema mimic-import/1):
  {schema, ok, format, set, kind, interactions, imported_from: [{path, hash}],
  wrote, warnings, next}
```

</details>

### `wf mimic export`

Rebuild the legacy files of an imported set from its cassette and compare the

Usage: `wf mimic export [options] <format> <set>`

<details><summary>Full help</summary>

```text
Usage: wf mimic export [options] <format> <set>

Rebuild the legacy files of an imported set from its cassette and compare the
canonical sha256 of each with the one recorded in provenance.imported_from: the
proof that the import lost nothing, offline and without the legacy files. Exit 1
when a file does not rebuild to its recorded hash. With --out the rebuilt files
(canonical JSON, sorted keys) are written under that directory at their recorded
paths.

Options:
  --out <dir>                 also write the rebuilt files here
  -h, --help                  display help for command

Output (schema mimic-export/1):
  {schema, ok, format, set, files: [{path, expected, actual?, ok}], wrote,
  warnings, next}
```

</details>

### `wf mimic capture`

The capture of one set on a runner, in four phases, in one call.

Usage: `wf mimic capture [options] <record|replay> <set>`

<details><summary>Full help</summary>

```text
Usage: wf mimic capture [options] <record|replay> <set>

The capture of one set on a runner, in four phases, in one call.

1. provision (--provision auto|only|skip, default auto): install the reference of the set
   as the [provision] block of its mimic.toml says (or the file its provision_file names,
   which sets of one app share: `//path` is from the repository root, any other path from
   the mimic.toml): the pinned source fetched at its commit, then each [[step]] of the
   action in order, each bounded by its timeout. Everything provisioning runs is third-party
   code, so it runs in a child environment (see below) and its output goes to stderr. A work directory whose
   marker key matches (same block, same commit, same action) is reused: auto skips it.
   only provisions and stops (no capture); skip never provisions and refuses, naming the
   command to run, a work directory with no marker or another one. A set without a
   [provision] block has nothing to provision (only refuses it).
2. capture, every child in the child environment below, plus the [env] of the [provision]
   block and the variables the set names (env_pass). record: runs `wf mimic record <set> --resume --max-minutes <chunk>`
   again and again (each call is a bounded chunk that leaves its checkpoint under
   <set>/raw/checkpoint) until the record is complete or --budget is spent. A complete
   record has raw/ deleted, is verified offline and is scanned for token-shaped values (a
   Bearer token, a JWT): any of them holds the set back (exit 1), because it is published
   to a bucket anyone can read. For a set that allows nondeterminism, a verify that fails
   only on stability accounting (the tags against stability-allowlist.json) does not hold
   the set back: it is reported as `verify.accounting_deferred`, and `wf mimic verify` at the
   commit is the check that the allowlist names the tagged ids. An incomplete one exits 1
   with the checkpoint kept and "incomplete": true; push the marker again to resume. The
   checkpoint is bound to the provision block (with its source commit), the corpus and the
   reference pin: one bound to anything else, or to nothing, is dropped and the record
   starts over (--fresh does so on purpose). A checkpoint with a token-shaped value in it is
   not uploaded ("checkpoint_upload": false). A wf-mimic whose `record` lacks --resume or
   --max-minutes fails at once with that message (exit 2). The [record] table of the set's
   mimic.toml sets allow_nondeterministic (default false: a stability check is kept) and
   extra `record` args.
   replay: replays the set against each of its [candidate.<name>] (or --candidate) and
   tabulates severity, counts and the first difference of every non-clean interaction;
   exit 1 when any candidate differs. A candidate of target "chain" is started by its replay
   from the launch command of the set (build it with a `when = "replay"` step); a target "orca"
   candidate with a launch command gets the pairing link the launcher prints, in its sidecar only.
3. candidate stop: a chain candidate stops when its replay ends.
4. publish (--publish, a record that is complete and was not held back): after the reference is
   gone, the masked set (the json, jsonl, toml, txt and md files, never raw/ or a dot file) is
   committed to the state ref (refs/wf/state of origin) as one run, so another checkout can
   `wf mimic fetch` it with git alone: records/sets/<set>/, the manifest (every file's size and
   sha256) at records/runs/<run>.json and the run at records/latest/<set>.json. Only the newest
   run of a set keeps its files; caps 60 MB a file, 200 MB a run. The push needs a token that
   may write refs (contents: write in a workflow); a refused push is a warning (`publish.ok`
   false), not a red record, because the set is also a workflow artifact.
Both actions append a markdown summary to --summary (default $GITHUB_STEP_SUMMARY).

Child environment (one allowlist, no inheritance): every program this verb starts (a provisioning
step, git, the record, verify and replay children, the reference and its sidecar, a candidate
launcher) gets PATH, HOME, locale, temp and CA settings, toolchain homes (CARGO_*, RUSTUP_*,
PNPM_*, NODE_*, GO*), and the MIMIC_*, WF_*, T3_* and GIT_CONFIG_* variables, minus any name that
looks like a credential (TOKEN, SECRET, PASSWORD, *_KEY, ...), plus what the set declares by
name: env_pass of a script target (the variables its sidecar gets) and `[reference]
env_from_vault = { OPENCODE_API_KEY = "OPENCODE_GO_API_KEY" }`: the variable the reference's program
reads and the registry key that holds its value. The verb reads the registry keys in memory from
the vault with secrets::load_values (and so from no other source) for a record only and puts the
variable in the environment of the reference's launcher and the reference alone; a replay or
--check never reads one. BWS_* and GITHUB_* enter no child, declared or not. A declared key that
the vault does not hold fails the record naming the key (never a value). Before anything is
uploaded the raw recording and the masked set are scanned for the exact value of every declared
key as well as for token shapes; a value found holds the set back (exit 1) naming the key and the
file, never the value, and the output of every child has the value replaced by the key's name.
`env_from_vault` is for `[reference]` only and both names are UPPER_SNAKE. A reference the host
starts itself (a spawned T3) cannot take it, or real agent CLIs, before mimic-script-host 0.1.9
is adopted: a record of such a set is refused before anything starts.

Block (paths relative to the file that declares them):
  [toolchain]                     what the runner sets up first, each checked against the tool:
    node = "24"                   node, python, go (24, 22.14, 22.14.0) and rust (those or
                                  stable); a new clone of a Rust, Go or Python program pins its own
  drivers = true                  install the repository's mimic drivers (pnpm install --filter
                                  mimic-drivers...) before a record's steps; default: when node is set
  workdir = "orca"                directory under the work root (default: the set's name)
  [source]                        optional: the reference's own repository
    repo = "https://..."          https, no credentials
    commit = "<40 hex>"           or: pin = "<pin file>", commit_pointer = "/commit"
  [env]                           NAME = "value" the capture sees; no credentials
  real_agents = ["opencode"]      agent CLIs the reference runs for real (claude and codex stay
  real_agents_pin = "<pin file>"  scripted): a record installs each into {work}/real-clis from the
                                  pin file ({"opencode": {"version", "release", "platforms":
                                  {"linux-x64": {"sha256"}, "linux-arm64": {"sha256"}}}}), the asset
                                  <release>/<name>-<platform>.tar.gz, refused unless it hashes to the
                                  pin; the pin file is required (a floating download is no pin)
  [[step]]                        name, run = ["program", "arg"...] (no shell),
    cwd, when, timeout_minutes    cwd defaults to {source} (else {work}); when is record
                                  (default), replay (builds the candidate) or always;
                                  timeout_minutes 1 to 180, default 30; its own env
  An env key that changes how programs are found or loaded (PATH, HOME, LD_*, NODE_OPTIONS, *_PROXY ...) is refused.
  Placeholders in env values, run and cwd: {repo} (the checkout), {work}, {source}, {set}.

Options:
  --provision <auto|only|skip>  phase 1 (default auto)
  --check                     validate the block and print what would run; install and capture nothing
  --force                     provision: start the work directory over
  --chunk <minutes>           record: minutes per call, 1 to 60 (default 10)
  --budget <minutes>          record: stop starting chunks after this long (default 100)
  --fresh                     record: delete the checkpoint first
  --publish                   record: publish the complete, clean set to the state ref (phase 4)
  --candidate <name>          replay: only this candidate
  --rows <prefix,...>         replay: only the rows that start with a prefix, and check the known gaps of that slice
  --out <dir>                 replay: write <set>.replay.json here
  --work-root <dir>           where work directories live (default $MIMIC_WORK_ROOT, else ~/.cache/mimic-work)
  --agents-cache <dir>        provision: a directory of release assets (by file name) used instead of the download; still checked against the pin
  --root <dir>                the checkout {repo} names (default: this one)
  --summary <file>            where the markdown summary is appended
  --run <id>                  the run id to name (default $GITHUB_RUN_ID, else local)
  -h, --help                  display help for command

Output (schema mimic-capture/1):
  provision: {state: ran|cached|skipped|checked|none, work, source?: {repo, commit, dir}, toolchain, env, key, steps: [names], ran?: [{name, seconds}]}
  record: {schema, ok, action, set, dir, run, captured, provision, complete, incomplete?, checkpoint_upload?, checkpoint_leaks?, chunks: [{n, seconds, complete,
  interactions}], chunk_minutes, interactions, nondeterministic, stable_pct, wall_seconds,
  raw_removed?, verify?: {ok, exit}, leaks?: [text], publish?: {ok, run?, sets?, files?, bytes?, fetch?, error?, next?}, error?, warnings, next}
  replay: {schema, ok, action, set, dir, run, captured, provision, candidates: [{candidate, severity, summary}],
  differences, wall_seconds, warnings, next}
  --check and --provision only: {schema, ok, action, set, dir, captured: false, provision, warnings, next}
```

</details>

### `wf mimic record-projects`

Record the hosted_project_* actions of rca-exec (project list, resolve, views, field set and

Usage: `wf mimic record-projects [options] <set-dir>`

<details><summary>Full help</summary>

```text
Usage: wf mimic record-projects [options] <set-dir>

Record the hosted_project_* actions of rca-exec (project list, resolve, views, field set and
clear) against a throwaway GitHub Projects v2 board, into the recorded set <set-dir>
(provenance.kind recorded; every gh call's argv, stdin, stdout and exit code is what the
real gh did). Setup creates a board named mla-recording-test-<run id> on the token's user
account (with a text field, a number field and a draft item); the run asks the real
executor for each action with a recording gh on its PATH; teardown deletes the board
whatever the run did; a guard first deletes any mla-recording-test-* board older than
--stale-minutes and no other. The token is GH_PROJECTS_RECORD_TOKEN (the environment, else
the vault), read in memory and given to gh only as GH_TOKEN; a recorded value that holds it
stops the write. A token without the scope project or read:org fails naming the scope
(X-OAuth-Scopes of `gh api -i user`; a fine-grained token sends none). The set is written
only when every action answered as expected.

Options:
  --teardown           only the guard and the deletion of the board the state file names (for an `if: always()` step)
  --stale-minutes <n>  age after which an mla-recording-test-* board is deleted (default 60)
  --run-id <id>        names the board (default $GITHUB_RUN_ID, else the pid)
  --state <file>       where the board of the run is noted for --teardown (default $TMPDIR/mimic-record-projects.state.json)
  --gh <path>          the gh to run (default the first on PATH)
  -h, --help           display help for command

Output (schema mimic-record-projects/1):
  {schema, ok, set, dir, mode, scopes, board: {title, number, deleted}?, stale: {deleted, kept, error?},
   actions: [{id, tool, name, ok, expected_ok, code}], recorded, files, error, problems, warnings, next}
Exit 0 recorded (or torn down), 1 an action, the teardown or the guard failed, 2 no token, a missing scope or no gh.
```

</details>

### `wf mimic scan`

Scan the output of a chain run that used real agent CLIs for the exact value of each

Usage: `wf mimic scan [options] <dir...>`

<details><summary>Full help</summary>

```text
Usage: wf mimic scan [options] <dir...>

Scan the output of a chain run that used real agent CLIs for the exact value of each
credential it held (and for token shapes) before anything is published. The CLIs that
ran for real are named by --clis or T3_CHAIN_CLIS (scripted, real, or real:claude,codex,
opencode); their values are read in memory (the vault, or the caller's environment
without one) and compared against every file under each directory. Nothing is printed
but the file and the registry key of a finding, never a value. A run with no real CLI
is skipped only when it is said to be scripted: with neither --clis nor T3_CHAIN_CLIS the
scan fails (exit 2) instead of guessing.

Options:
  --clis <mode>        scripted | real | real:<names> (required unless $T3_CHAIN_CLIS is set)
  -h, --help           display help for command

Output (schema mimic-scan/1):
  {schema, ok, real_clis, scanned, findings: ["<file> holds the value of <KEY>"], warnings, next}
Exit 0 clean or skipped, 1 findings (hold the output back), 2 no mode, a missing key or a bad directory.
```

</details>

### `wf mimic exec`

Run a command (a test that drives real agent CLIs, such as the T3 chain's integration

Usage: `wf mimic exec [options] -- <command...>`

<details><summary>Full help</summary>

```text
Usage: wf mimic exec [options] -- <command...>

Run a command (a test that drives real agent CLIs, such as the T3 chain's integration
tests) with the credentials of the CLIs it is to run for real, then scan what the run
wrote. The credentials are read in memory (the vault, or the caller's environment
without one) and reach only the command: each CLI's own variable, and for Codex a
CODEX_HOME holding its decoded login, in a directory removed afterwards. The command
gets the default-deny child environment plus T3_CHAIN_REAL_CLIS (names),
T3_CHAIN_EXECUTOR_ENV (the variables to hand its executor), T3_CHAIN_CLI_HOME and
MIMIC_REAL_CLI_DIR; the test crate reads those and never resolves a credential. The
command's stdout goes to this verb's stderr, so stdout is one JSON object.
The modes are --clis or T3_CHAIN_CLIS: scripted (nothing resolved, nothing scanned), real,
or real:claude,codex,opencode. With neither the verb fails (exit 2) instead of guessing.
`codex-ci` is the second Codex login (CODEX_CI_OAUTH_JSON_B64), named on its own because
`real` is the other three: it is restored to <home>/providers/codex/auth.json (the file
0600, the directory 0700) and CODEX_HOME names that directory, so the service's own
process adapter finds it. Codex refreshes it while it runs and the refresh token is
single-use, so this verb writes a changed login back to the vault itself after the
command, whatever the command's result (the CI deploy credential, in this process alone;
`wf secret rotate-login codex-ci`'s rules: a login of another account is refused, an
unchanged one writes nothing). A write-back that fails is a failure (the vault's login
is dead until `wf secret login codex-ci` runs again). It cannot be named with codex.
One executor process runs every real CLI, so each can read the others' environment
variables there (a known gap, docs/gaps/t3-chain-real-clis.md).

Options:
  --clis <mode>        scripted | real | real:<names> (required unless $T3_CHAIN_CLIS is set)
  --cli-dir <dir>      the directory of the pinned CLI binaries (default $MIMIC_REAL_CLI_DIR)
  --scan <dirs>        comma-separated directories to scan after the run, besides $WF_TEST_OUTPUT_DIR
  --skip-when-empty    a named credential that holds no value skips the run (exit 0, "skipped" says why,
                       the command never starts) instead of failing with exit 2
  -h, --help           display help for command

Output (schema mimic-exec/1):
  {schema, ok, ran, real_clis, command, exit, scanned, findings: ["<file> holds the value of <KEY>"], codex_login_rotated,
   login_written_back: {"<KEY>": "updated" | "unchanged" | "refused" | "failed"}, warnings, next}
  (a skipped run is {schema, ok: true, ran: false, skipped, ...} without exit)
Exit 0 the command passed and the output is clean, 1 the command failed or a finding (hold the output back),
2 no mode or command, a missing key or CLI directory. A rotated Codex login is a warning, never printed.
```

</details>

### `wf mimic fetch`

Download a published run (wf mimic capture record --publish) into this checkout: every file of

Usage: `wf mimic fetch [options] <run-id|latest>`

<details><summary>Full help</summary>

```text
Usage: wf mimic fetch [options] <run-id|latest>

Download a published run (wf mimic capture record --publish) into this checkout: every file of
every set is read from the state ref (git fetch of refs/wf/state), its sha256 is
checked against the manifest, and it is written to the set's directory (paths from
the checkout root, never outside it). A run that a newer one replaced is refused. A file that does not match writes nothing more. `latest` takes
the newest run of --set. Then verify the set and commit it.

Options:
  --set <name>                only this set (needed for latest)
  --root <dir>                the checkout to write into (default: this one)
  -h, --help                  display help for command

Output (schema mimic-fetch/1):
  {schema, ok, run, sets: [{name, dir, files}], warnings, next}
```

</details>

### `wf mimic scan-release`

```text
Usage: wf mimic scan-release --app conductor|orca|t3 --artifact <path> [--interactions <file>...]

Read RPC definitions from a shipped release without running it or checking out its
source. Pass a macOS app bundle or the unpacked server file. Conductor reads the
native helper's symbols using nm and rustfilt. Orca reads RPC definitions from
orcad-server.js. T3 reads WS_METHODS tables from app.asar or its shipped server
executable or JavaScript bundle. Requires Python 3.11 or later.

Repeat --interactions to compare one or more Mimic interactions.jsonl files.
The JSON report lists the artifact hash, app version when available, discovered
RPC names, request and terminal reply counts, and recorded names absent from
the scan. Verify that
recordings are from the intended release when drawing coverage conclusions.
HTTP routes and command variants nested inside RPC payloads are outside the
scan. Run wf mimic coverage for the existing source-based phone coverage reports.

Output (schema mimic-release-scan/1):
  {schema, ok, app?, scope?, artifact?, recordingCount?, counts?, operations?,
   observedWithoutOperation?, error?, next?, evidence?, warnings?}
  0 scan completed; 2 input or environment error.
```

### `wf mimic coverage`

Scan the pinned phone app and build its coverage table

Usage: `wf mimic coverage --app t3|orca [--check] [--by-oracle] [--traces <dir|bundle>] [--rows <prefix,...>] [--root <dir>] [--base <rev>]`

Examples:

```sh
wf mimic coverage --app t3
wf mimic coverage --app orca --check
```

<details><summary>Full help</summary>

```text
Usage: wf mimic coverage --app t3|orca [--check] [--by-oracle] [--traces <dir|bundle>] [--rows <prefix,...>] [--root <dir>] [--base <rev>]

Scan the pinned phone app and build its coverage table. The reference is
references/t3code (pinned by tooling/t3-conformance/t3-pin.json) or
references/orca (tooling/orca-conformance/orca-pin.json). The scan follows the
phone's import graph (apps/mobile into packages/client-runtime; mobile/ into
src/shared) and counts a library method only when the phone uses its
declaration. It writes docs/plans/rca-parity/coverage/<app>-methods.json; the
table <app>.json and <app>.md are built from that list, the hand-kept
<app>-decisions.json (milestones by row id or `prefix*`, T3 command targets,
not-offered and excluded rows) and what the mapper answers today (t3 serve's
RPC, command and mutation lists and its HTTP routes). A row is served only with
evidence: a passing test of a complete integration chain run whose method-hit
trace shows the row's call answered and, for a command or mutation whose target
is agent:<method>, that method answered in the same call's window. The evidence
of record is the checked-in <app>-evidence.json (row to the test, the agent
methods and the executor tools); a row the mapper only answers stays pending,
with a note, and a row with a `reverify` note in the decisions stays pending
whatever a trace says (the mapper refuses it, or answers without doing it).
A row whose decision says `"oracle": "mimic"` is served only by a `wf mimic replay
--suite` trace: a call labelled `diff` clean or allowlisted, in a test whose
`cassette` is `recorded`; a chain call, a drift, or an authored or imported
cassette never serves it. Its evidence entry then names `oracle`, `diff` and
`cassette`, and the table's note shows them.

A served row needs `"oracle": "mimic"` or an `unrecordable` reason in its decision
(why no recording can show it); a row with neither fails the check (rule
served-without-oracle), and the evidence file keeps only those rows.

--traces refreshes the evidence from a run: the test output dir
(WF_TEST_OUTPUT_DIR, every <suite>/trace.json under it), one trace.json, or the
bundle.json `wf test publish` made of the run (a path or its URL; its `traces`
list is read). A write rewrites <app>-evidence.json and the tables from it; a
check compares the checked-in evidence with it. Without --traces the checked-in
evidence stands, so a check never needs the run. The evidence records where the
traces were read only as a URL or a path inside the repository (--traces paths
under the root are made relative); an absolute or scratch path is left out, and
a checked-in file that has one fails the check.

--by-oracle prints, in place of the table, which test serves each served row and
whether a recording could. It reads the checked-in <app>.json, the decisions, the
row labels of the interactions of every set under clis/<app>-serve/cassettes whose
provenance kind is `recorded` and the set's known-gaps.json (no server runs), and
writes docs/plans/rca-parity/coverage/<app>-oracle.md. Each served row has a class:
a = recorded, with no gap listed or only drift gaps; b = recorded, with a gap listed
as breaking; c = no interaction in any recorded set; d = no recording can show it
(the row's decision has an `unrecordable` reason, or its test is on the
`unrecordableTests` list of <app>-decisions.json, which starts empty). The md also
lists, per behaviour test file in clis/<app>-serve/tests/integration, the host state
its source sets up that the mimic driver cannot: a scripted agent turn
(Script::of, .script(, Turn::), the gh double (start_hosted, HostedClis), a restart
(restart_serve), a clock and a service started with its own environment
(start_with_env, e.g. a model API double); comments are skipped. With --check nothing is written
and a differing md fails (rule stale; chain-source-missing when evidence names a
test file that is gone). It takes only --app, --check and --root. Output: {ok, app,
mode, by: "oracle", served, counts: {a, b, c, d}, chainCounts (the same for the
rows a behaviour test serves), recordedSets, chainTests: [{file, rows, tests,
hostState}], problems, wrote}.

Without the reference checked out, the table is rebuilt from the checked-in
method list. A reference checked out at another commit than its pin is refused
for a write.

Options:
  --app <t3|orca>             The phone app
  --check                     Write nothing: fail when the checked-in files
                              (the evidence file too, with --traces) differ
                              from what is built, a row has no milestone or
                              decidedBy of the form M<n>, a T3
                              command row has no target of the form
                              agent:<method>, state:<key> or t3-local, a
                              not-offered row has no reason, a row claims
                              served without evidence, the evidence names a row
                              the table does not serve, a trace names a row the
                              phone does not reach, or pending rose
  --by-oracle                 Classify each served row by what a recording shows
                              and scan the behaviour tests' host state
                              (<app>-oracle.md)
  --traces <dir|bundle>       The method-hit traces of a run: a test output
                              dir, a trace.json, or a bundle.json (path or URL)
  --rows <prefix,...>         With --traces: refresh only the rows whose id starts
                              with a prefix; the evidence of the other rows stays
                              as checked in and only these rows' problems show
  --root <dir>                The repository root (default: the git top level)
  --base <rev>                What pending is compared with (default HEAD when
                              the table is dirty, else HEAD^); a commit since it
                              whose message carries 'parity: pin-bump' may
                              raise it
  -h, --help                  display help for command

Output, one JSON object: {ok, app, mode, source: "reference-scan" or
"methods-list", reference: {dir, head, pin, atPin}, counts, summary: {rows,
served, pending, notOffered, excluded, flagged, answeredByMapper, byKind,
pendingByMilestone}, evidence: {file, rows, refreshedFrom (a URL or a repository path, else null)}, problems: [{rule,
message, rows}], wrote (write mode)}.
Rules: stale, unassigned, untargeted, incomplete-decision,
served-without-evidence, served-without-oracle, stale-evidence, unknown-trace-row, stale-decision,
pending-rose, scratch-trace-path. A write reports the
problems and exits 0; --check exits 1 on any. A refusal prints {ok: false,
app, error, next} and exits 1.
```

</details>

### `wf mimic track`

Follow the real servers the phone apps are conformed to

Usage: `wf mimic track check|bump --app t3|orca [--root <dir>]`

Examples:

```sh
wf mimic track check --app t3
wf mimic track bump --app orca
wf mimic track plan --message "[track t3 orca]"
wf mimic track report --plan plan.json --inputs out --out report
```

<details><summary>Full help</summary>

```text
Usage: wf mimic track check|bump --app t3|orca [--root <dir>]
       wf mimic track plan (--message <text> | --file <path|->) [--root <dir>]
       wf mimic track report --plan <plan.json> --inputs <dir> --out <dir> [--run <id>] [--sha <commit>]

Follow the real servers the phone apps are conformed to. T3 is the npm package
`t3` (pinned in tooling/t3-conformance/t3-pin.json, its release on
github.com/pingdotgg/t3code); Orca is the newest GitHub release of
stablyai/orca (tooling/orca-conformance/orca-pin.json). No verb prompts and
every line on stdout is one JSON object (schema mimic-track/1).

check   Compare the pin with the newest release. A pin that is behind is data,
        not a failure (exit 0):
        {schema, ok, app, pinned, latest, drifted, next}
bump    Write the pin at the newest release (a pin already there is left alone).
        T3: version, commit, release URL, npm integrity and the size and sha256
        of each pinned platform's tarball (from the release's SHA256SUMS).
        Orca: version and the commit of the release tag. Reports
        {schema, ok, app, pinned, latest, drifted, bumped, wrote, commit,
        rerecord: [cassette sets], stale: [what to regenerate], review: [pin
        fields only a person can set], next}.
plan    Read the [track <app>... [chunk=<minutes>] [fresh]] marker of a commit
        message (a line of its own that begins with `[track `), check each app
        it names and print {schema, ok, go, apps, chunk, fresh, drifted,
        verdicts: [the check verdicts], record_marker, next}. record_marker is
        the [record <set>...] marker of the sets of the drifted apps, for
        `wf ci plan mimic --message`, or null when no pin is behind. sets lists
        the sets it names.
report  Fold a tracker run into one drift report. --inputs holds the capture
        outputs (<set>.record.json and <set>.replay.json of `wf mimic capture`,
        coverage-<app>.json of `wf mimic coverage`); --out gets
        drift-report.json {schema mimic-track-report/1, ok, run, sha, apps:
        [{app, pinned, latest, drifted, status: current|incomplete|
        discrepancies|needs-work|clean, sets: [{set, recorded, replay}],
        coverage}], next}, summary.md, and report.json + report.html (a
        flow-report/1) that `wf test publish <out>` makes a run bundle of.
        Prints the drift report; ok is false only when a capture did not finish.

The newest release is read from the public services; WF_TRACK_NPM,
WF_TRACK_GITHUB_API and WF_TRACK_GITHUB_WEB name others, and GITHUB_TOKEN (sent
to the GitHub API only) lifts its rate limit. A service that cannot be reached
or answers differently is {ok: false, error, next} and exit 1; a line that
does not parse exits 2.

Options:
  --app <name>                t3 or orca (check, bump)
  --message <text>            the commit message (plan)
  --file <path>               read it from a file, or - for stdin (plan)
  --plan, --inputs, --out     the plan.json, the capture outputs and the report dir (report)
  --run, --sha                the workflow run and the commit the report names (report)
  --root <dir>                the repository root (default: this checkout)
  -h, --help                  display help for command
```

</details>

### `wf mimic conductor prepare`

```text
Usage: wf mimic electron conductor prepare <fixture-dir> [--app <Conductor.app>]

Verify the vendor signatures and SHA-256 pin for Conductor 0.101.2 on macOS.
Prepare a private, locally signed copy with separate renderer and native data
directories. Sign into a synthetic fixture account and import its test repository
once before recording. Requires Python 3.11 or later, Node 22.12 or later, and pnpm.

Output (schema mimic-conductor/1): {ok, version, fixture, sha256} or {ok, error}.
```

### `wf mimic electron conductor prepare`

```text
Usage: wf mimic electron conductor prepare <fixture-dir> [--app <Conductor.app>]

Verify the vendor signatures and SHA-256 pin for Conductor 0.101.2 on macOS.
Prepare a private, locally signed copy with separate renderer and native data
directories. Sign into a synthetic fixture account and import its test repository
once before recording. Requires Python 3.11 or later, Node 22.12 or later, and pnpm.

Output (schema mimic-conductor/1): {ok, version, fixture, sha256} or {ok, error}.
```

### `wf mimic conductor setup-transparent`

```text
Usage: wf mimic electron conductor setup-transparent [--noninteractive]

Install or update the required macOS helper for Mimic's --transparent runs.
Setup authorizes exactly the installed loopback helper for your macOS account.
Use --noninteractive on a macOS CI runner with administrator access via sudo.
```

### `wf mimic electron conductor setup-transparent`

```text
Usage: wf mimic electron conductor setup-transparent [--noninteractive]

Install or update the required macOS helper for Mimic's --transparent runs.
Setup authorizes exactly the installed loopback helper for your macOS account.
Use --noninteractive on a macOS CI runner with administrator access via sudo.
```

### `wf mimic conductor run`

```text
Usage: wf mimic electron conductor run <reference|replay|mapper> <fixture-dir> <script.lua>
       --out <new-dir> [--publish] [--offscreen] [--prepare-js <file>]
       [--set <cassette-dir>] [--listener 127.0.0.1:<port>]
       [--journey-driver <executable>] [--transparent]
       [--account-listener 127.0.0.1:<port>]
       [--record-set <cassette-dir>] [--mask <value=stand-in,...>]
       [--reply-path <fixture-path=local-path,...>] [--settle-ms <ms>]
       [--startup-link <workspace-chat-url>]

Run one browser harness script against the fixture renderer. Reference starts the
vendor native server. Replay starts Mimic from the required --set. Mapper sends
the renderer to the required --listener for a running local adapter. --publish
publishes the browser report and recording for the synthetic fixture.
--journey-driver treats the script argument as a task file and runs the named executable
with --task, --daemon-url, --cdp-endpoint and --out. Its report goes in the new output
directory. Publish it after checking the observed outcome.
--offscreen keeps the Electron window hidden while the browser harness drives
and records the renderer. The result includes its paint evidence.
--transparent uses a temporary macOS PF lease for record, replay or mapper.
It requires the loopback helper installed by wf mimic conductor setup-transparent.
--startup-link passes a copied Conductor workspace chat URL to the private
fixture at startup. Prepare the fixture again if it predates the offscreen focus guard.
--prepare-js evaluates the fixture script in the renderer before recording.
The expression returns true when ready and false while the fixture loads.
Reference mode with --record-set routes native traffic through Mimic. The
profile path and additional --mask values are replaced in the cassette and
normalised the same way during replay. A newly prepared fixture can send its
account API calls to --account-listener. Use this option with an account stub and
synthetic account values in the disposable profile. During replay, --reply-path restores
selected workspace paths in socket replies for local file reads. Use --mask for
matching those local paths in requests. The saved cassette keeps the fixture paths.
--settle-ms overrides the replay proxy quiet interval for held replies.

Output (schema mimic-conductor/1): {ok, mode, cdpEndpoint, proxyListener,
  nativePort, accountListener?, report, exit, offscreen?, bundle?, replay?, recorded?, error?}. The private fixture persists.
```

### `wf mimic electron conductor run`

```text
Usage: wf mimic electron conductor run <reference|replay|mapper> <fixture-dir> <script.lua>
       --out <new-dir> [--publish] [--offscreen] [--prepare-js <file>]
       [--set <cassette-dir>] [--listener 127.0.0.1:<port>]
       [--journey-driver <executable>] [--transparent]
       [--account-listener 127.0.0.1:<port>]
       [--record-set <cassette-dir>] [--mask <value=stand-in,...>]
       [--reply-path <fixture-path=local-path,...>] [--settle-ms <ms>]
       [--startup-link <workspace-chat-url>]

Run one browser harness script against the fixture renderer. Reference starts the
vendor native server. Replay starts Mimic from the required --set. Mapper sends
the renderer to the required --listener for a running local adapter. --publish
publishes the browser report and recording for the synthetic fixture.
--journey-driver treats the script argument as a task file and runs the named executable
with --task, --daemon-url, --cdp-endpoint and --out. Its report goes in the new output
directory. Publish it after checking the observed outcome.
--offscreen keeps the Electron window hidden while the browser harness drives
and records the renderer. The result includes its paint evidence.
--transparent uses a temporary macOS PF lease for record, replay or mapper.
It requires the loopback helper installed by wf mimic conductor setup-transparent.
--startup-link passes a copied Conductor workspace chat URL to the private
fixture at startup. Prepare the fixture again if it predates the offscreen focus guard.
--prepare-js evaluates the fixture script in the renderer before recording.
The expression returns true when ready and false while the fixture loads.
Reference mode with --record-set routes native traffic through Mimic. The
profile path and additional --mask values are replaced in the cassette and
normalised the same way during replay. A newly prepared fixture can send its
account API calls to --account-listener. Use this option with an account stub and
synthetic account values in the disposable profile. During replay, --reply-path restores
selected workspace paths in socket replies for local file reads. Use --mask for
matching those local paths in requests. The saved cassette keeps the fixture paths.
--settle-ms overrides the replay proxy quiet interval for held replies.

Output (schema mimic-conductor/1): {ok, mode, cdpEndpoint, proxyListener,
  nativePort, accountListener?, report, exit, offscreen?, bundle?, replay?, recorded?, error?}. The private fixture persists.
```

### `wf mimic proxy`

Observe the native T3 mobile app against the server it is configured for

Usage: `wf mimic proxy [options] --upstream <url> --out <file>`

Examples:

```sh
wf mimic proxy --upstream http://127.0.0.1:8787 --listen 127.0.0.1:8788 --out /tmp/t3-proxy.jsonl --duration 300
wf mimic proxy --upstream http://127.0.0.1:8787 --out /tmp/t3-proxy.jsonl --max-events 200
```

The runbook is `docs/runbooks/observe-the-native-t3-mobile-app.md`: it starts the
T3 server, points the phone at the proxy and reads the file.

<details><summary>Full help</summary>

```text
Usage: wf mimic proxy [options] --upstream <url> --out <file>

Observe the native T3 mobile app against the server it is configured for: a
reverse proxy on the loopback that forwards every byte and writes what crossed
as an ordered, correlated JSONL. This verb writes shapes for a person to read;
`wf mimic proxy record` writes a cassette set `wf mimic proxy replay` can answer
a client from.

The upstream is one local T3 server: only a loopback address is accepted
(127.0.0.0/8, ::1 or localhost), and the proxy listens on a loopback address
too, so it observes the app on this machine and nothing else. The upstream's
own path and query are ignored; the app's request paths are forwarded as they
are. No refusal names the URL or the address: they may carry a credential of
their own.

Forwarding is faithful: the method, the target, the headers (the Authorization
header and the cookies among them) and the body go to the server untouched, so
the app keeps working, and the server's answer comes back as it was. A socket
is relayed frame by frame in both directions; the compression offer is dropped
so that the frames stay readable. Every ordinary exchange is one connection,
closed after the answer.

What is written is the shape of what crossed, never a value: the HTTP verb,
the route's own words, the names of the query parameters, the header names,
the JSON keys, the envelope's tag, the RPC method name and the type of every
leaf. A credential, a ticket, an authorization value, a pairing code, a cookie
and the user's own text cannot reach the file: a path segment or a query name
that is not one of the server's route words becomes <seg> or <param>, and no
value of any kind is written.

A name is free text on the wire, so a name the vocabulary of the pinned T3
fixtures does not know is masked as well: a JSON key becomes <key>, a header
name <header>, an envelope tag <tag>, an RPC method <method> and an HTTP verb
<verb>. Each masked name keeps a place of its own, so no entry of a body is
merged away. What survives is what the pinned fixtures know: the JSON keys,
the header names and the RPC method names of the T3 wire (the OAuth form keys
among them), the tags of the orchestration socket and the verbs of HTTP.

The file (schema mimic-proxy/1) is one JSON object per line:
  header        {"schema","kind":"header","tool","started_at","upstream","listen"}
  http.request  {"schema","kind","seq","exchange","method","route","query","headers","body"}
  http.response {"schema","kind","seq","exchange","status","headers","body"}
  ws.open       {"schema","kind","seq","connection","route","query","status"}
  ws.refused    {"schema","kind","seq","connection","route","query","status","body"}
  ws.frame      {"schema","kind","seq","connection","direction","envelope","method"?,"request"?,"payload"}
  ws.close      {"schema","kind","seq","connection","direction"?,"code"?,"tcp"}
  error         {"schema","kind","seq","what"}
  footer        {"schema","kind":"footer","lines","http","ws","errors"}

seq counts the traffic lines from 1, in the order they were seen. exchange
(e1, e2, ...) ties a request to its answer, connection (c1, c2, ...) a socket's
lines together, and request (r1, r2, ...) the frames of one orchestration
request to the chunks and the exit that answer it. A request id is told apart
by the connection it came on, so two sockets that name their requests alike
are not mixed up. A body is a shape: an object's fields by name, an array's
length and the shape of its first item, a leaf's type.

The run ends when --duration is spent, when --max-events lines are written, or
on Ctrl-C; the file is complete up to its last line. --ready <file> writes the
address the proxy listens on as soon as it does. An --out file that holds a run
of its own is never written over: name another file. The file is written for
its owner alone, and a run whose file cannot be written fails instead of
pretending to have observed the traffic.

Options:
  --upstream <url>        the T3 server to observe (http://127.0.0.1:<port>)
  --out <file>            the JSONL file to write
  --listen <addr>         where to listen (default 127.0.0.1:0)
  --duration <seconds>    stop after this long
  --max-events <n>        stop after this many traffic lines
  --ready <file>          write the listening address here once the proxy is up
  -h, --help              display help for command

Output (schema mimic-proxy/1):
  {schema, ok, upstream, listen, out, lines, http: {requests, responses, methods, routes}, ws: {connections, frames, methods}, errors, warnings, next}
Exit 0 clean, 1 a connection failed, 2 a usage or environment error.
```

</details>

### `wf mimic setup`

```text
Usage: wf mimic setup [--service <Mac network service>] [--noninteractive]

Install the transparent desktop and managed simulator proxy helpers together
on macOS with one administrator authorization. Subsequent capture and restore
commands use their scoped helpers without a password prompt.

The managed simulator helper defaults to wifi, the macOS Wi-Fi service.
Use --service to select a custom macOS network service. On hosted macOS CI,
pass --noninteractive when the runner already has sudo access.

Output (schema mimic-setup/1): {ok, service, transparent, managed_proxy} or {ok: false, error}.
```

### `wf mimic proxy setup`

```text
Usage: wf mimic proxy setup [--service <Mac network service>] [--noninteractive]

Install the managed simulator proxy helper on macOS. Setup needs administrator
access once per Mac and authorized account. The default `wifi` selects the macOS
Wi-Fi service. You can also pass a custom macOS network service name.
The helper changes HTTP and HTTPS settings only on the selected network service.
It accepts loopback proxy addresses and restores only its own protected snapshot.

Use `--proxy-service wifi` for managed record, replay, and restore on Wi-Fi.
For a custom service, use its name in setup and in those commands.
These commands reuse the installed helper without asking for a password.
On hosted macOS CI, use --noninteractive when the runner already has sudo access.

Output (schema mimic-proxy-setup/1): {ok, service} or {ok: false, error}.
```

### `wf mimic proxy record`

Record a client against its server as a replayable cassette set

Usage: `wf mimic proxy record [options] --set <dir> (--upstream <url> | --allow-host <host,...> --ca-out <file>)`

Examples:

```sh
wf mimic proxy record --set /tmp/t3-open-chat --upstream http://127.0.0.1:18498 --listen 127.0.0.1:18499 --preset t3 --duration 300
wf mimic proxy record --set /tmp/t3-open-chat --upstream http://127.0.0.1:18498 --trace /tmp/t3-open-chat.shape.jsonl --secret-env T3_PAIRING_TOKEN
```

<details><summary>Full help</summary>

```text
Usage: wf mimic proxy record [options] (--set <dir> | --run-root <dir>) (--upstream <url> | --allow-host <host,...>)

Record a client against the server it is configured for, as a cassette set a
replay can answer from. The proxy is the same loopback reverse proxy as
`wf mimic proxy`: point the app at the address it listens on, and every
request goes on to the one upstream untouched. Where `wf mimic proxy` writes
the shape of what crossed and no value, this verb keeps the values a replay
needs, and nothing else:

  wf mimic proxy record --set /tmp/t3-open-chat --upstream http://127.0.0.1:18498 \
    --listen 127.0.0.1:18499 --preset t3 --duration 300
  wf mimic proxy replay /tmp/t3-open-chat --listen 127.0.0.1:18499

With --allow-host the verb is an explicit proxy instead: the client is told to
use the address it listens on as its HTTP and HTTPS proxy, and asks for hosts
by name.

  wf mimic proxy record --set /tmp/api-run --allow-host api.fixture.test,127.0.0.1:8443 \
    --ca-out /tmp/mimic-ca.pem --listen 127.0.0.1:18700 --duration 300

A host on the list is intercepted: the client meets a certificate of a test CA
made for this run, and the real server's certificate is validated against the
public roots and --upstream-ca before anything is sent to it. The CA's
certificate is written to --ca-out for the test environment to trust; its key
exists only in the memory of the verb. The startup message and --ready JSON
include enrollment.url (a DER certificate download), its SHA-256 fingerprint
and install, trust and removal steps. Every other host
is tunnelled unread, so the other apps of the device keep working. HTTP/1.1
and WebSocket are read, and the proxy offers nothing else to an intercepted
client. "gaps" says what the recording does not cover: hosts whose client
rejected the test CA (rejected_ca), connections without a shared ALPN protocol
(unsupported_alpn, for example clients that offer only HTTP/2), hosts whose
certificate did not validate
(untrusted_upstream), hosts that passed through unread (tunnelled), and
approved hosts no connection asked for (never_seen: a client that bypassed the
proxy, or never used them). An exchange is written with its full address
(row `http:GET https://host/path`).

The cassette is written when the run ends. After --duration, --max-events or Ctrl-C, traffic is sanitised in memory before writing:

  - a credential becomes a fixture value (fx-access-token-1), the same one
    wherever that credential appears, so a replay keeps the relationship
    between a pairing grant, the token it bought, the ticket that token
    bought and the request that carries it. A credential is the value of an
    Authorization header, a cookie, a JSON key, form key or query parameter
    the rules name (the secret-key rule of rules.json, plus access_token,
    refresh_token, subject_token, credential, token, ticket, wsTicket,
    password and their kin), a Bearer token or a JWT anywhere, and every
    value --secret-env names;
  - the home and the temp directory of this machine become /fixture/home and
    /fixture/tmp, its host name fixture-host and the user name fixture-user,
    in any case, and a name inside a tailnet (*.ts.net) one fixture name;
    --mask adds more;
  - a run that cannot be made safe is not written at all (exit 1): a body the
    proxy could not read (compressed), or a token-shaped value that is still
    there after sanitising. The verb asks the server for uncompressed bodies.

Ids, timestamps and the text of the fixture stay as they were: the recording
is of synthetic accounts, repositories and messages, and a client replayed
against it needs them whole. The rules of rules.json mask what varies between
runs only when a replay matches a request and when a check diffs an answer.

The set is <dir>/cassette.json, interactions.jsonl, rules.json and mimic.toml
(schema mimic-cassette/1): one interaction per HTTP exchange (row
`http:GET /path`) and one per socket (row `ws:/path`) with every frame in wire
order. A set whose mimic.toml has a [reference] with a pin is stamped
`recorded` with that pin's hash; any other is `authored`: a fixture, not
evidence of a reference. A set that holds a recording is never written over.
A new set recorded with --preset t3 gets [proxy.replay] ignore_keys =
["httpSnapshotFallback", "afterSequence"] in its mimic.toml (see
`wf mimic proxy replay`).

Run `wf mimic proxy setup --service <name>` once before a managed simulator session.
The managed simulator session journals its previous proxy and trust before
changing them. The proxy restores that state on exit or SIGTERM. If the
process is killed, use `wf mimic proxy restore` with the same device and
proxy service.

With --client-ip, the explicit listener accepts only that peer and refuses
hosts outside --allow-host. Bind a specific private or link-local address
with --listen and configure the phone's proxy manually.
Use --ca-name to keep the phone's CA in private Mac state across runs.
Install and trust its public certificate once, then reuse the same name.
For a fixed phone endpoint with direct forwarding outside the selected
hosts, put `wf mimic proxy gateway` in front of this loopback recorder.
For unattended restarts, give the recorder an existing private directory
with --run-root. Every launch creates a separate cassette, live trace and,
for explicit capture, public CA file under it. A stable --ready file points
to the current cassette and trace. With --set, explicit capture still needs
--ca-out.

Options:
  --set <dir>             the cassette set to write
  --run-root <dir>        create separate private recording paths on each launch
  --upstream <url>        the server to record (http://127.0.0.1:<port>)
  --upstream-source <IP> bind outgoing connections to this loopback address
  --allow-host <host[:port]>,...  be an explicit proxy, and read these hosts only
  --device <UDID>        manage trust and proxy for this disposable simulator
  --proxy-service <name> with --device: Mac network service to change and restore
  --client-ip <IPv4>     restrict a private explicit listener to one phone IP
  --allow-host-proxy     allow the Mac proxy change on a developer Mac
  --ca-out <file>         with --allow-host: where the test CA's certificate is written
  --ca-name <name>       with --client-ip: reuse a Mac-local CA across record and replay
  --upstream-ca <pem>     with --allow-host: one more CA a real server's certificate may chain to
  --listen <addr>         where to listen (default 127.0.0.1:0)
  --preset default|t3     the rules a new set gets (default: ids and times;
                          t3: the rules of the T3 conformance sets). A
                          rules.json already in <dir> is used as it is
  --secret-env <NAME,...> variables whose values must never be written
  --mask <value>=<stand-in>,...  more values of this machine to replace
  --trace <file>          also write the shape trace of `wf mimic proxy`
  --source <text>         what was recorded (client build, journey)
  --recorded-on <text>    where it was recorded
  --duration <seconds>    stop after this long
  --max-events <n>        stop after this many events
  --ready <file>          write the listening address here once the proxy is up
  -h, --help              display help for command

Output (schema mimic-proxy-record/1):
  {schema, ok, set, kind: recorded|authored, upstream, listen, interactions, http, ws, upstream_connections,
  fixtures: {<kind>: count}, failures, enrollment?, device_session?, gaps: {intercepted?, tunnelled, refused, rejected_ca, unsupported_alpn?, untrusted_upstream, never_seen}, wrote, warnings, next}
Exit 0 written and clean, 1 a connection failed or the run could not be made
safe (then "error" says where, never the value), 2 a usage or environment error.
```

</details>

### `wf mimic proxy replay`

Answer an unmodified client from a cassette set, with no server

Usage: `wf mimic proxy replay [options] <set>`

Examples:

```sh
wf mimic proxy replay /tmp/t3-open-chat --listen 127.0.0.1:18499 --duration 120
WF_TEST_OUTPUT_DIR=/tmp/out wf mimic proxy replay /tmp/t3-open-chat --suite wf-mimic-proxy-t3 --fail-fast
```

<details><summary>Full help</summary>

```text
Usage: wf mimic proxy replay [options] <set>

Answer an unmodified client from a cassette set, with the server it was
recorded against stopped. Point the app at the address the verb listens on,
exactly as it was pointed at `wf mimic proxy record`:

  wf mimic proxy replay /tmp/t3-open-chat --listen 127.0.0.1:18499 --duration 120
  WF_TEST_OUTPUT_DIR=/tmp/out wf mimic proxy replay /tmp/t3-open-chat --suite wf-mimic-proxy-t3 --fail-fast

The verb opens no connection of its own: there is no upstream to name, and
"upstream_connections" in the output is the count of connections this process
tried to open, which is 0.

A set recorded with --allow-host is replayed the same way: with --allow-host
the verb is an explicit proxy. An approved host is answered from the cassette
under a test CA made for this run (its certificate goes to --ca-out, its key
is never written), and every other host is refused with a 403, so nothing
leaves the machine. "gaps" names the refused hosts and the clients that
rejected the test CA, alongside intercepted connection counts. The startup
message and --ready JSON include enrollment.url (a DER certificate download),
its SHA-256 fingerprint and install, trust and removal steps. The replay CA
is new, so it must be trusted separately from the recording CA.

  wf mimic proxy replay /tmp/api-run --allow-host api.fixture.test --ca-out /tmp/mimic-ca.pem --listen 127.0.0.1:18700

An HTTP request is answered by the recording with the same verb, route, query
and body. Credentials are compared by name, not by value, so a client that
holds its own token is served. A request is first compared as it is, then
with the rules of the set's rules.json applied (ids a client makes up,
timestamps). The nth equal request gets the nth recording; once every equal
recording has answered, the first answers again ("reused").

Two more things may differ, because an unmodified client is not the same on
every run. A key the set's mimic.toml lists under [proxy.replay] ignore_keys
is taken out of both sides (a flag the client sends only when it resumes), and
a value of this machine the client still holds from the run that was recorded
(the home and temp directory, the host and user name, a tailnet name, and what
--mask adds) is compared as the fixture value the recording has in its place.

The set may also list rebase_time = ["expiresAt"] under [proxy.replay].
Named absolute timestamps in JSON HTTP and WebSocket replies are shifted by
the difference between replay start and the cassette's recorded_at. The
proxy accepts RFC 3339 text and integer Unix timestamps in seconds or
milliseconds. For integers it chooses the unit closest to recorded_at.
Relative durations such as expires_in should stay out of rebase_time.

A socket whose replies name the request they answer (the T3 orchestration
socket, JSON-RPC) is replayed by request: a request takes the recorded request
of the same method and payload, and gets that one's recorded replies, in
recorded order, under the id the live client chose. A reply the recording
shows after other requests waits until the client has made those too, or has
been quiet for --settle-ms. A Ping is answered with a Pong. Any other socket
is a strict script: the recorded frames, in their order.

A request the recording does not have is a mismatch: the client gets a 502
(header x-mimic-mismatch) or its socket is closed with code 1011, the run
exits 1, and "mismatches" names the route or method, why, the request as
received (credentials masked) and the nearest recording with its place in the
cassette (interactions.jsonl:<line>, step <n>) and the fields that differ.

Run `wf mimic proxy setup --service <name>` once before a managed simulator session.
The managed simulator session journals its previous proxy and trust before
changing them. The proxy restores that state on exit or SIGTERM. If the
process is killed, use `wf mimic proxy restore` with the same device and
proxy service.

With --client-ip, the explicit listener accepts only that peer and refuses
hosts outside --allow-host. Bind a specific private or link-local address
with --listen and configure the phone's proxy manually.
Use the same --ca-name as the recording to keep the phone's existing trust.

Options:
  --listen <addr>         where to listen (default 127.0.0.1:0)
  --duration <seconds>    stop after this long
  --settle-ms <ms>        how long a client is quiet before held replies go out (default 300)
  --fail-fast             stop at the first mismatch
  --allow-host <host[:port]>,...  be an explicit proxy for these hosts, and refuse every other
  --device <UDID>        manage trust and proxy for this disposable simulator
  --proxy-service <name> with --device: Mac network service to change and restore
  --client-ip <IPv4>     restrict a private explicit listener to one phone IP
  --allow-host-proxy     allow the Mac proxy change on a developer Mac
  --ca-out <file>         with --allow-host: where the test CA's certificate is written
  --ca-name <name>       with --client-ip: reuse a Mac-local CA across record and replay
  --mask <value>=<stand-in>,...  more values of this machine, as given to the record
  --reply-path <fixture-path>=<local-path>,...  restore selected paths in WebSocket JSON replies
  --suite <name>          write $WF_TEST_OUTPUT_DIR/<name>/report.json
  --ready <file>          write the listening address here once the replay is up
  -h, --help              display help for command

Output (schema mimic-proxy-replay/1):
  {schema, ok, set, kind, listen, upstream_connections, enrollment?, device_session?, gaps, http: {matched, reused}, ws: {connections, matched, reused},
  mismatch_count, mismatches: [{protocol, what, connection?, reason, received, nearest?: {interaction, cassette, step?, diff}}],
  unused, evidence: {report}, warnings, next}
Exit 0 every request had a recording, 1 a mismatch, 2 a usage or environment error.
```

</details>

### `wf mimic proxy gateway`

Keep one phone proxy endpoint across capture runs.

```text
Usage: wf mimic proxy gateway --listen <Mac IPv4:port> --client-ip <phone IPv4>
                             --allow-host <host[:port],...> --recorder <loopback:port>
                             [--replay <loopback:port>] [--mode-file <file>] [--ready <file>]

Set the phone's Wi-Fi proxy to the gateway address once. Keep the gateway
and recorder running across fuzzer jobs. In record mode, connections go
directly to public destinations when the recorder is down. While it is up,
only new connections to the selected hosts go to the recorder. Other
HTTPS traffic remains encrypted end to end. The gateway writes no traffic
files and does not change the phone's network settings.

Run a capture on the named loopback address, with the same hosts and
`--client-ip 127.0.0.1` for an IPv4 loopback recorder. Use the existing
`--ca-name` and trusted profile. The trace is written during capture, and
stopping the recorder seals the replayable cassette.

Initialize a private --mode-file with `wf mimic proxy mode record --mode-file <file>`.
Use the same command with `pass-through` to skip interception or `replay`
to route the selected hosts to the dedicated replay endpoint. If that
endpoint is down, replay requests fail without reaching the origin.
Switching modes closes connections to the selected hosts so they reconnect
through the new route. For isolated verification of zero upstream
connections use the offline replay listener directly.

The Mac must be awake and reachable at the configured Wi-Fi address.
```

### `wf mimic proxy mode`

Select the gateway route for new connections.

```text
Usage: wf mimic proxy mode <record|replay|pass-through> --mode-file <file>

Set the mode for the gateway listening on the phone's configured endpoint.
Point the gateway at the same file. Changing the mode reconnects selected
hosts through the new route. Other connections continue uninterrupted.
Record forwards the selected hosts to the recorder when it is running.
Replay forwards those hosts to the replay listener and never falls back
to the origin. Pass-through sends traffic directly without interception.
```

### `wf mimic proxy restore`

Recover device settings after an interrupted Mimic run.

```text
Usage: wf mimic proxy restore --device <UDID> --proxy-service <name> [--allow-host-proxy]

Restore the HTTP and HTTPS proxy settings and CA trust from an interrupted
managed simulator recording or replay. Use the same simulator, network
service and XDG_STATE_HOME as the original run. On a developer Mac, specify
--allow-host-proxy. Keep the helper installed for the configured network service.
An active run holds the journal lock.

Output (schema mimic-proxy-restore/1):
  {schema, ok, restored, device_session: {device, proxy_service}}
Exit 0 restored or already clean, 2 the journal or device could not be restored.
```

### `wf mimic proxy check`

Check a server against what a recorded client and its reference said

Usage: `wf mimic proxy check [options] <set> --addr <host:port>`

Examples:

```sh
wf mimic proxy check docs/plans/orca-mobile-interface/reference/t3/native-open-chat --addr 127.0.0.1:3775
wf mimic proxy check /tmp/t3-open-chat --addr 127.0.0.1:3775 --bind-env fx-subject-token-1=PAIRING --suite wf-mimic-proxy-check
```

<details><summary>Full help</summary>

```text
Usage: wf mimic proxy check [options] <set> --addr <host:port>

Check a server against what a recorded client and its reference said. Every
interaction of the set is played to the candidate in recorded order: an HTTP
exchange as the recorded request, a socket as the recorded client frames, each
sent once the candidate has answered what the recording shows before it. What
the candidate answers is masked with the set's rules and compared with the
recording, as `wf mimic replay` compares ([diff] of the set's mimic.toml: fold,
breaking_paths, ignore_dirs; its allowlist).

  wf mimic proxy check docs/plans/orca-mobile-interface/reference/t3/native-open-chat --addr 127.0.0.1:3775
  PAIRING=<a pairing code the candidate minted for this run> \
    wf mimic proxy check <set> --addr 127.0.0.1:3775 --bind-env fx-subject-token-1=PAIRING --suite wf-mimic-proxy-check

A candidate hands out credentials and ids of its own. Where a recorded answer
holds a fixture value (fx-access-token-1) or an id and the candidate's answer
holds another value at the same place, the two are bound, and later requests
carry the candidate's value: the token it issued, the ticket that token
bought, the thread it created. A value the candidate cannot hand out by itself
(a pairing grant minted for this run) is bound with --bind-env, which names
the variable that holds it, so the value is never on the command line.

"first" is the first thing that differs: the HTTP route or the RPC method it
belongs to ("what"), where the recording has it (interactions.jsonl:<line>),
the path inside the interaction, the recorded and the answered value (masked
by the rules, so no credential is printed) and "evidence": observed when the
set is a recording of a pinned reference, authored when it is a fixture
someone made. A candidate that does not answer at all fails that interaction
with "error".

Options:
  --addr <host:port>      the candidate, on the loopback
  --bind-env <fixture>=<VARIABLE>,...  fixture values of the set and the variables that hold the candidate's
  --settle-ms <ms>        how long the candidate is quiet before its replies count as complete (default 300)
  --allowlist <file>      replace the allowlist of mimic.toml
  --suite <name>          write $WF_TEST_OUTPUT_DIR/<name>/report.json and trace.json
  -h, --help              display help for command

Output (schema mimic-proxy-check/1):
  {schema, ok, set, kind, candidate, connections, severity, summary: {total, clean, allowlisted, drift, breaking},
  first?: {interaction, what, cassette, path, expected?, actual?, error?, evidence: observed|authored},
  results, evidence: {report, trace}, warnings, next}
Exit 0 nothing differs, 1 a difference, 2 a usage or environment error.
```

</details>

## agent-config

### `wf agent-config`

The .agents/ contract rendered into every tool's config

Usage: `wf agent-config [options] [command]`

Examples:

```sh
wf agent-config
```

<details><summary>Full help</summary>

```text
Usage: wf agent-config [options] [command]

The .agents/ contract rendered into every tool's config

Options:
  -h, --help       display help for command

Commands:
  sync [options]   Render the .agents/ contract into every tool config; --check
                   only reports whether the generated files are current
```

</details>

### `wf agent-config sync`

Render the .agents/ contract into every tool config

Usage: `wf agent-config sync [options]`

| Option | Meaning |
|---|---|
| `--check` | Only report whether the generated files are current |

Examples:

```sh
wf agent-config sync --check >/dev/null 2>&1 && return
wf agent-config sync >/dev/null 2>&1
```

<details><summary>Full help</summary>

```text
Usage: wf agent-config sync [options]

Render the .agents/ contract into every tool config

Options:
  --check     Only report whether the generated files are current
  -h, --help  display help for command
```

</details>

### `wf agent-config save-memory`

Encrypt local Basic Memory Markdown notes into .agents/basic-memory.enc for Git.

Usage: `wf agent-config save-memory`

<details><summary>Full help</summary>

```text
Usage: wf agent-config save-memory

Encrypt local Basic Memory Markdown notes into .agents/basic-memory.enc for Git.

Options:
  -h, --help  display help for command
```

</details>

## run

### `wf run`

Build, check or test a package, or everything a change reaches. A target whose inputs have not changed since it last passed is not run again.

Usage: `wf run <package> [test|build|check]`, `wf run --changed [test|build|check]`

<details><summary>Full help</summary>

```text
Usage: wf run <package> [test|build|check] [options]
       wf run <package>:<target>... [options]
       wf run --changed [test|build|check] [options]

Build, check or test a package. A target whose inputs have not changed since it last passed is not run again: its saved output is
printed. Without a kind, checks and tests are run.

Arguments:
  <package>           a package by name (@feature/coding-agent), short name (pipeline) or folder (clis/pipeline)
  <package>:<target>  single targets as the answers of this command name them (crate-pipeline:flow)

Options:
  --changed           every target that reads a file changed since origin/dev, uncommitted changes included
  --plan              say what would run and why, and run nothing
  --fresh             run the targets even if they passed before; what they build on is still replayed
  --parallel <count>  how many targets run at once (default 4)
  -h, --help          display help for command

The last line of stdout is one JSON object: {"ok", "ran", "replayed", "failed"}, or {"ok", "run", "saved"} with --plan.
```

</details>

## secret

### `wf secret`

Manage secrets (macOS Keychain locally; Bitwarden in production — pick with --backend or SECRETS_BACKEND)

Usage: `wf secret [options] [command]`

Examples:

```sh
wf secret get/env, bws secret get/list, or a variable captured from one
```

<details><summary>Full help</summary>

```text
Usage: wf secret [options] [command]

Manage secrets (macOS Keychain locally; Bitwarden in production — pick with
--backend or SECRETS_BACKEND)

Options:
  -h, --help                            display help for command

Commands:
  list [options]                        Show all registered secrets and their
                                        sources
  get [options] <KEY>                   Print raw value (exits 1 if missing)
  set <KEY> [value]                     Store secret (reads from stdin if value
                                        omitted) — macOS backend only
  delete <KEY>                          Remove secret — macOS backend only
  rotate-login [options] <provider>     Write the login a CI run refreshed back to
                                        the vault (codex, codex-ci)
  env [options]                         Print KEY=value lines for all available
                                        secrets (eval-safe)
  sync-env [options] [keys...]          Resolve keys (or --for <app>) through
                                        the active backend and write a .env —
                                        the deploy-time replacement for
                                        hand-editing .env over SSH
  cache clear                           Remove the local encrypted copy of the
                                        vault (see `wf secret cache --help`)
  doctor [options]                      Compare the registry against the vault
                                        in BOTH directions and exit non-zero on
                                        drift — a registered key the backend
                                        cannot resolve, or a vault secret
                                        nothing maps to
  scope-check [options]                 Check each CI job's keys against
                                        their scopes (open jobs read no
                                        ci-deploy key) — JSON, never a value
  scope-compare [options]               Per CI scope, the keys the vault holds
                                        against the registry and a keyed hash
                                        of each value, to compare two runner
                                        kinds — JSON, never a value
  push-notes [options]                  Sync each secret's registry description
                                        into its Bitwarden note (one-way:
                                        registry -> vault). DRY RUN unless
                                        --apply
  create [options] <KEY> <PROJECT_ID>   Create a vault secret, using its
                                        registry description as the note. DRY
                                        RUN unless --apply
  update [options] <KEY>                Replace an EXISTING vault secret's value
                                        in place, keeping its key, note, project
                                        and id — the rotation path, and how a
                                        `--placeholder` secret gets filled in.
                                        Refuses if the key is not already in the
                                        vault. DRY RUN unless --apply
  rename [options] <FROM_KEY> <TO_KEY>  Rename a vault secret in place,
                                        preserving its id (so UUID-addressed
                                        consumers keep working). DRY RUN unless
                                        --apply
  move [options] <KEY> <PROJECT_ID>     Move a vault secret to another project
                                        in place, keeping its key, value, note
                                        and id. DRY RUN unless --apply
  registry                              Secrets registry maintenance
  login                                 Every sign-in a person does from their
                                        phone: a tool's (`wf secret login
                                        <tool>`), or a web page in any browser
                                        here (`wf secret login show`)
  help [command]                        display help for command
```

</details>

### `wf secret cache`

Remove the local copy of the vault. With the Bitwarden backend a wf command reads the vault once and keeps an encrypted copy (XChaCha20-Poly1305, keyed from the access token, 0600) for an hour (WF_SECRETS_CACHE_TTL_SEC), so later commands do not wait on it and a vault outage does not stop them: a copy up to a week old stands in with a warning. The write-capable source is never kept.

Usage: `wf secret cache [options] clear`

Examples:

```sh
wf secret cache clear
```

<details><summary>Full help</summary>

```text
Usage: wf secret cache [options] clear

Remove the local copy of the vault. With the Bitwarden backend a wf command reads
the vault once and keeps an encrypted copy (XChaCha20-Poly1305, keyed from the
access token, 0600) for an hour (WF_SECRETS_CACHE_TTL_SEC), so later commands do
not wait on it and a vault outage does not stop them: a copy up to a week old
stands in with a warning. The write-capable source is never kept.

Environment: WF_SECRETS_CACHE=off skips it, =refresh fetches and rewrites it;
WF_CACHE_DIR moves it (default ~/.cache/wf). `wf secret sync-env` always
refreshes, and a successful vault write clears it.

Options:
  -h, --help  display help for command
```

</details>

### `wf secret create`

Create a vault secret, using its registry description as the note. DRY RUN unless --apply

Usage: `wf secret create [options] <KEY> <PROJECT_ID>`

| Option | Meaning |
|---|---|
| `--value <value>` | the secret value |
| `--value-stdin` | read the value from stdin — the ONLY way to get a secret into the vault without it appearing in argv (visible to `ps`) or in shell history |
| `--value-from <KEY>` | copy the value from an existing registered secret (never printed) |
| `--placeholder` | create with a PLACEHOLDER_FILL_ME value, to be filled in by hand later |
| `--apply` | actually create it (default is a dry run that changes nothing) |

Examples:

```sh
wf secret create
```

<details><summary>Full help</summary>

```text
Usage: wf secret create [options] <KEY> <PROJECT_ID>

Create a vault secret, using its registry description as the note. DRY RUN
unless --apply

Options:
  --value <value>     the secret value
  --value-stdin       read the value from stdin — the ONLY way to get a secret
                      into the vault without it appearing in argv (visible to
                      `ps`) or in shell history
  --value-from <KEY>  copy the value from an existing registered secret (never
                      printed)
  --placeholder       create with a PLACEHOLDER_FILL_ME value, to be filled in
                      by hand later
  --apply             actually create it (default is a dry run that changes
                      nothing)
  -h, --help          display help for command
```

</details>

### `wf secret delete`

Remove secret — macOS backend only

Usage: `wf secret delete [options] <KEY>`

Examples:

```sh
wf secret delete OLD_UNUSED_TOKEN
```

<details><summary>Full help</summary>

```text
Usage: wf secret delete [options] <KEY>

Remove secret — macOS backend only

Options:
  -h, --help  display help for command
```

</details>

### `wf secret doctor`

Compare the registry against the vault in BOTH directions and exit non-zero on drift — a registered key the backend cannot resolve, or a vault secret nothing maps to

Usage: `wf secret doctor [options]`

| Option | Meaning |
|---|---|
| `--backend <name>` | override the active backend (macos &#124; bitwarden) |
| `--if-available` | exit 0 with a skip notice when no vault credential is present at all, instead of failing — for `arch`/CI, where a contributor or a fork has no vault access and a hard failure would get the check deleted |

Examples:

```sh
wf secret doctor --backend bitwarden --if-available
wf secret doctor --backend bitwarden
```

<details><summary>Full help</summary>

```text
Usage: wf secret doctor [options]

Compare the registry against the vault in BOTH directions and exit non-zero on
drift — a registered key the backend cannot resolve, or a vault secret nothing
maps to. A secret that is kept although nothing reads it any more stands in
clis/secrets/src/data/retired.json with the reason, and does not fail.

Options:
  --backend <name>  override the active backend (only: bitwarden)
  --if-available    exit 0 with a skip notice when no vault credential is
                    present at all, instead of failing — for `arch`/CI, where a
                    contributor or a fork has no vault access and a hard failure
                    would get the check deleted
  -h, --help        display help for command
```

</details>


### `wf secret verify`

Check that every secret an app's deploy carries is usable, not only present: hygiene for all (no stray whitespace or newline), then the shape and the read-only provider call that the secret's own registry entry names (`check` in clis/secrets/src/data/registry.json; a secret with none carries an `uncheckable` reason). Prints JSON (app, ok, a finding per key with its status and the checks that ran) and never a value. Exits 1 when any secret is missing or unusable; a provider that does not answer is reported as "unchecked", never as a failure.

Usage: `wf secret verify [options]`

| Option | Meaning |
|---|---|
| `--for <app>` | the app whose secrets to check (a `sync-env --for` group) |
| `--scope <scope>` | check the keys of one CI scope (ci-open &#124; ci-deploy) against the token's vault project instead of an app's group |
| `--backend <name>` | override the active backend (macos &#124; bitwarden) |

Examples:

```sh
wf secret verify --for leetcode-backend
wf secret verify --for agent-shell --backend bitwarden
```

<details><summary>Full help</summary>

```text
Usage: wf secret verify [options]

Check that every secret an app's deploy carries is usable, not only present:
hygiene for all (no stray whitespace or newline), then the shape and the
read-only provider call that the secret's own registry entry names (`check` in
clis/secrets/src/data/registry.json; a secret with none carries an
`uncheckable` reason). Prints JSON (app, ok, a finding per key with its status
and the checks that ran) and never a value. Exits 1 when any secret is missing or unusable; a provider that does not
answer is reported as "unchecked", never as a failure.

With --scope the check is of a CI vault project instead of an app: every
registry key whose `scope` is the one named must be in the project the token
reads (`missing`), and the project must list no key of another scope
(`exposed`, with that key's scope). Prints JSON (scope, ok, keys, missing,
exposed) with names only. Exits 1 on any missing or exposed key.

Options:
  --for <app>       the app whose secrets to check (a `sync-env --for` group)
  --scope <scope>   check a CI vault project instead: ci-open | ci-deploy
  --backend <name>  override the active backend (only: bitwarden)
  -h, --help        display help for command
```

</details>

### `wf secret env`

Print KEY=value lines for all available secrets (eval-safe)

Usage: `wf secret env [options]`

| Option | Meaning |
|---|---|
| `--backend <name>` | macos &#124; bitwarden |
| `--keys <list>` | only these registry keys (or env var names), comma-separated |

Examples:

```sh
wf secret env --backend bitwarden
wf secret env prints every resolved secret value at once — redirected to a file, piped into a dump or network command, or fo
```

<details><summary>Full help</summary>

```text
Usage: wf secret env [options]

Print KEY=value lines for all available secrets (eval-safe)

Options:
  --backend <name>  only: bitwarden
  --keys <list>     only these registry keys (or env var names), comma-separated
  -h, --help        display help for command
```

</details>

### `wf secret get`

Print raw value (exits 1 if missing)

Usage: `wf secret get [options] <KEY>`

| Option | Meaning |
|---|---|
| `--backend <name>` | macos &#124; bitwarden |

Examples:

```sh
wf secret get VNC_AUTH_TRIGGER_SECRET --backend bitwarden
wf secret get CHAT_AGENT_API_SECRET
```

<details><summary>Full help</summary>

```text
Usage: wf secret get [options] <KEY>

Print raw value (exits 1 if missing)

Options:
  --backend <name>  only: bitwarden
  -h, --help        display help for command
```

</details>

### `wf secret list`

Show all registered secrets and their sources

Usage: `wf secret list [options]`

| Option | Meaning |
|---|---|
| `--backend <name>` | macos &#124; bitwarden |

Examples:

```sh
wf secret list is used, then it does not fire even alongside a dump command
wf secret list --backend bitwarden
```

<details><summary>Full help</summary>

```text
Usage: wf secret list [options]

Show all registered secrets and their sources

Options:
  --backend <name>  only: bitwarden
  -h, --help        display help for command
```

</details>

### `wf secret login`

Run `wf secret login cf` or `wf secret login az` for local provider sign-in. These commands require the corresponding CLI on PATH and use device sign-in by default. Add `--browser` to open a browser. The provider CLI stores the session locally, and CI credentials live in Bitwarden Secrets Manager.

Every sign-in only a person can do, done from their phone. For a web page in any browser on this machine: `wf secret login show`. Never build a viewer for it.

Log a tool in (claude, codex, ...) by its own link: `wf secret login <tool>` runs the tool's login here, prints the link to open on any device (a phone is enough) and, where the tool shows one, the one-time code, waits until the login finished and stores the credential in the vault: codex and codex-ci the base64 of `auth.json`, claude the token `claude setup-token` prints as the plain string (both need the vault write token and the secret to exist, else create it with `wf secret create`). Neither the token nor the file is ever printed; the login's private directory (owner-only, in memory) is removed afterwards. `claude` asks for the code its web page shows: paste it when run in a terminal, or run `wf secret login claude --code <code>` from another shell, which hands it to the waiting login through a private control file. A tool with no link login (opencode, gemini, gcloud, leetcode), and any tool given `--vnc`, logs in through the shared VNC desktop's browser instead: the login stays on the VM and agent-shell gets its credential. `--copy` also writes the files the tool's config declares copyable to this machine's home. `--clear` empties the tool's vault secrets first (and removes its copyable files here).

Usage: `wf secret login [options] [command]`

| Option | Meaning |
|---|---|
| `--browser` | open the provider CLI’s browser sign-in for `cf` or `az` |
| `--copy` | also write the finished login's credential file to this machine's home (not for claude, which leaves no file) |
| `--clear` | log the tool out first (its credential files here, its vault secrets and, with `--vnc`, the VM's files and login browser's cookies), so the login starts from nothing |
| `--vnc` | log in through the shared VNC desktop's browser, not by the tool's own link (the only mode of a tool with no link login) |
| `--code <code>` | hand the code the web page shows to the waiting `wf secret login <tool>` (claude), then return |

Examples:

```sh
wf secret login codex
wf secret login claude
wf secret login claude --code <code>
wf secret login gcloud --clear --copy
wf secret login cf
wf secret login az --browser
```

<details><summary>Full help</summary>

```text
Usage: wf secret login [options] [command]

Every sign-in only a person can do, done from their phone. For a web page in any
browser on this machine: `wf secret login show`. Never build a viewer for it.

Log a tool in (claude, codex, ...) by its own link: `wf secret login <tool>`
runs the tool's login here, prints the link to open on any device (a phone is
enough) and, where the tool shows one, the one-time code, waits until the login
finished and stores the credential in the vault: codex and codex-ci the base64
of auth.json, claude the token `claude setup-token` prints as the plain string
(both need the vault write token and the secret to exist, else create it with
`wf secret create`). Neither the token nor the file is ever printed; the
login's private directory (owner-only, in memory) is removed afterwards.
`claude` asks for the code its web page shows: paste it when run in a terminal,
or run `wf secret login claude --code <code>` from another shell, which hands
it to the waiting login through a private control file. A tool with no link
login (opencode, gemini, gcloud, leetcode, mobbin), and any tool given `--vnc`, logs in
through the shared VNC desktop's browser instead: the login stays on the VM and
agent-shell gets its credential. `--copy` also writes the files the tool's
config declares copyable to this machine's home. `--clear` empties the tool's
vault secrets first (and removes its copyable files here).

`wf secret login cf` and `wf secret login az` use the installed provider CLI.
Complete device sign-in from its link or add --browser to open your browser.
The provider CLI stores the session locally. CI credentials live in Bitwarden
Secrets Manager.

Options:
  --browser      open the provider's browser sign-in (cf and az)
  --copy         also write the finished login's credential file to this
                 machine's home (not for claude, which leaves no file)
  --clear        log the tool out first (its credential files here, its vault
                 secrets and, with --vnc, the VM's files and login browser's
                 cookies), so the login starts from nothing
  --vnc          log in through the shared VNC desktop's browser, not by the
                 tool's own link (the only mode of a tool with no link login)
  --code <code>  hand the code the web page shows to the waiting
                 `wf secret login <tool>` (claude), then return
  -h, --help     display help for command

Commands:
  list        List login tools, their mode (link, vnc or local) and any vault key
  show        Hand a browser that runs on this machine to a person, by a link for
              their phone, until they are signed in
  capture     Run an ARBITRARY interactive login on the shared VNC desktop from a
              JSON spec and capture the credential out of the browser
  done        Signal that an interactive login is finished (what actually
              captures a browser-only flow's credential)
  launch-url  Navigate the shared VNC desktop's browser to an allowlisted URL
  listener    Run the auth-session listener (inside the shared desktop)
  help [command]  display help for command
```

</details>

#### `wf secret login show`

Hand a browser to a person for a sign-in only they can do: the page of a browser that runs on this machine, through a page made for a phone, behind a link that works on the tailnet and with its token only. The run waits until the page's address starts with `--until`, then closes the page; the link says "Signed in. You can close this page." until the next one is shown. A command of ours calls `wf_login::show`.

Usage: `wf secret login show --cdp <endpoint> --until <address> [--minutes <n>]`

| Option | Meaning |
|---|---|
| `--cdp <endpoint>` | debugging address, as in `http://127.0.0.1:9222` |
| `--until <address>` | what the page's address starts with once signed in |
| `--minutes <n>` | how long the link works (default and most: 720) |

Examples:

```sh
wf secret login show --cdp http://127.0.0.1:9222 --until https://example.com/home
```

<details><summary>Full help</summary>

```text
Usage: wf secret login show --cdp <endpoint> --until <address> [--minutes <n>]

Hand a browser to a person for a sign-in only they can do. It shows the page of
a browser that runs on this machine (its debugging address, from
`--remote-debugging-port`; headless will do, except for Google's sign-in, which
refuses it) through a page made for a phone: a picture of it, taps, scrolling, a keyboard and paste.
The first line holds the link. It works on the tailnet only, or on this machine
alone where there is no tailnet, and for nobody without its token, so give it to
the person and never put it in an issue, a commit or a log. The run waits until
the page's address starts with --until, prints a second line and closes the
page: the link then says "Signed in. You can close this page." until the next
one is shown. A stopped run closes it too. The sign-in stays in that browser's
profile.

For a command of ours, call `wf_login::show` instead, as
`wf design publish --sign-in` does for the browser in its container.

Options:
  --cdp <endpoint>   debugging address, as in http://127.0.0.1:9222
  --until <address>  what the page's address starts with once signed in
  --minutes <n>      how long the link works (default and most: 720)
  -h, --help         display help for command

Result: {ok, command, link, minutes}, then {ok, command, at}: the address
without its query. A failure is {ok: false, error, next}.
```

</details>

#### `wf secret login capture`

Run an ARBITRARY interactive login on the shared VNC desktop from a JSON spec: open a URL, let a human finish it on their phone, then capture the credential out of the browser and deliver it wherever the spec says. Nothing about the spec's tool needs to exist in this codebase.

Usage: `wf secret login capture [options]`

| Option | Meaning |
|---|---|
| `--spec <path>` | Path to a JSON spec file |
| `--spec-json <json>` | The JSON spec inline |

Examples:

```sh
wf secret login capture --spec <spec.json>
```

<details><summary>Full help</summary>

```text
Usage: wf secret login capture [options]

Run an ARBITRARY interactive login on the shared VNC desktop from a JSON spec:
open a URL, let a human finish it on their phone, then capture the credential
out of the browser and deliver it wherever the spec says. Nothing about the
spec's tool needs to exist in this codebase. It needs the listener of
clis/vnc-auth-capture deployed; without one, use `wf secret login show`.

Options:
  --spec <path>       Path to a JSON spec file
  --spec-json <json>  The JSON spec inline
  -h, --help          display help for command
```

</details>

#### `wf secret login done`

Signal that an interactive login is finished. This is what actually captures the credential for a browser-only flow -- until it runs, the credential exists nowhere but the browser.

Usage: `wf secret login done [options] <sessionId>`

Examples:

```sh
wf secret login done {}\n
```

<details><summary>Full help</summary>

```text
Usage: wf secret login done [options] <sessionId>

Signal that an interactive login is finished. This is what actually captures the
credential for a browser-only flow -- until it runs, the credential exists
nowhere but the browser.

Options:
  -h, --help  display help for command
```

</details>

#### `wf secret login launch-url`

Navigate the shared VNC desktop's browser to <url> (e.g. a magic-link URL copied out of an inbox the desktop has no access to). The origin must be allowlisted (claude.ai, console.anthropic.com, auth.openai.com, chatgpt.com, accounts.google.com) -- the listener rejects anything else before it ever reaches the desktop.

Usage: `wf secret login launch-url [options] <url>`

Examples:

```sh
wf secret login launch-url
```

<details><summary>Full help</summary>

```text
Usage: wf secret login launch-url [options] <url>

Navigate the shared VNC desktop's browser to <url> (e.g. a magic-link URL copied
out of an inbox the desktop has no access to). The origin must be allowlisted
(claude.ai, console.anthropic.com, auth.openai.com, chatgpt.com,
accounts.google.com) -- the listener rejects anything else before it ever
reaches the desktop.

Options:
  -h, --help  display help for command
```

</details>

#### `wf secret login list`

List login tools, their mode (link, vnc or local) and any vault key.

Usage: `wf secret login list [options]`

Examples:

```sh
wf secret login list
```

<details><summary>Full help</summary>

```text
Usage: wf secret login list [options]

List login tools, their mode (link, vnc or local) and any vault key

Options:
  -h, --help  display help for command
```

</details>

#### `wf secret login listener`

Run the auth-session listener (inside the shared desktop container): mints the tokened desktop link, keeps the browser presenting as a phone, captures browser-only credentials on `done` and relays credential files back to agent-shell. Configured by the VNC_AUTH_* environment.

Usage: `wf secret login listener [options]`

Examples:

```sh
wf secret login listener
```

<details><summary>Full help</summary>

```text
Usage: wf secret login listener [options]

Run the auth-session listener (inside the shared desktop container): mints the
tokened desktop link, keeps the browser presenting as a phone, captures
browser-only credentials on `done` and relays credential files back to
agent-shell. Configured by the VNC_AUTH_* environment.

Options:
  -h, --help  display help for command
```

</details>

### `wf secret move`

Move a vault secret to another project in place, keeping its key, value, note and id — how a key reaches the machine accounts that read that project (the deploy read token reads mobile-learning-deploy-secrets only). DRY RUN unless --apply

Usage: `wf secret move [options] <KEY> <PROJECT_ID>`

| Option | Meaning |
|---|---|
| `--apply` | actually move (default is a dry run that changes nothing) |

Examples:

```sh
wf secret move CH_BACKEND_HOST 65501031-2ee6-4d57-9e45-b48e0175233f --apply
```

<details><summary>Full help</summary>

```text
Usage: wf secret move [options] <KEY> <PROJECT_ID>

Move a vault secret to another project in place, keeping its key, value, note
and id — how a key reaches the machine accounts that read that project (the
deploy read token reads mobile-learning-deploy-secrets only). DRY RUN unless
--apply

Options:
  --apply     actually move (default is a dry run that changes nothing)
  -h, --help  display help for command
```

</details>

### `wf secret push-notes`

Sync each secret's registry description into its Bitwarden note (one-way: registry -> vault). DRY RUN unless --apply

Usage: `wf secret push-notes [options]`

| Option | Meaning |
|---|---|
| `--apply` | actually write the notes (default is a dry run that changes nothing) |
| `--verbose` | also list the registered-but-absent-from-vault keys individually (they are only counted by default) |

Examples:

```sh
wf secret push-notes --apply
```

<details><summary>Full help</summary>

```text
Usage: wf secret push-notes [options]

Sync each secret's registry description into its Bitwarden note (one-way:
registry -> vault). DRY RUN unless --apply

Options:
  --apply     actually write the notes (default is a dry run that changes
              nothing)
  --verbose   also list the registered-but-absent-from-vault keys individually
              (they are only counted by default)
  -h, --help  display help for command
```

</details>

### `wf secret registry`

Secrets registry maintenance

Usage: `wf secret registry [options] [command]`

Examples:

```sh
wf secret registry sync
```

<details><summary>Full help</summary>

```text
Usage: wf secret registry [options] [command]

Secrets registry maintenance

Options:
  -h, --help      display help for command

Commands:
  sync            Rebuild wf after editing registry.json (the registry is
                  compiled into it), then re-run the same drift check the
                  pre-commit hook runs
  help [command]  display help for command
```

</details>

#### `wf secret registry sync`

Rebuild wf after editing registry.json (the registry is compiled into it), then re-run the same drift check the pre-commit hook runs

Usage: `wf secret registry sync [options]`

<details><summary>Full help</summary>

```text
Usage: wf secret registry sync [options]

Rewrite service-kit's derived copy of registry.json, rebuild wf (the registry is
compiled into it), then re-run the same drift check the pre-commit hook runs

Options:
  -h, --help  display help for command
```

</details>

### `wf secret rename`

Rename a vault secret in place, preserving its id (so UUID-addressed consumers keep working). DRY RUN unless --apply

Usage: `wf secret rename [options] <FROM_KEY> <TO_KEY>`

| Option | Meaning |
|---|---|
| `--additive` | keep the old key and copy the value to the new one — the zero-window path for a secret a running deploy resolves by name |
| `--apply` | actually rename (default is a dry run that changes nothing) |

Examples:

```sh
wf secret rename --additive
```

<details><summary>Full help</summary>

```text
Usage: wf secret rename [options] <FROM_KEY> <TO_KEY>

Rename a vault secret in place, preserving its id (so UUID-addressed consumers
keep working). DRY RUN unless --apply

Options:
  --additive  keep the old key and copy the value to the new one — the
              zero-window path for a secret a running deploy resolves by name
  --apply     actually rename (default is a dry run that changes nothing)
  -h, --help  display help for command
```

</details>

### `wf secret scope-compare`

For each CI scope (ci-open, ci-deploy), list the registry keys, the keys the scope's vault project holds, the ones it lacks, a hash of each name list and a keyed hash (HMAC-SHA256 of key name and value under the nonce) of every value held. Run it on two runner kinds with the same `--nonce` and diff the JSON. Prints JSON and never a value. Exits 1 when a scope lacks a registry key, except a key that only deploy groups list as optional (listed as missingOptional).

Usage: `wf secret scope-compare [options]`

| Option | Meaning |
|---|---|
| `--json` | accepted; the output is always JSON |
| `--nonce <text>` | the key to hash with, at least 16 characters (default: a random one for this run, printed in the output) |
| `--backend <name>` | override the active backend (macos \| bitwarden) |

Examples:

```sh
wf secret scope-compare --json --nonce "$RUN_NONCE" > scopes-$RUNNER_NAME.json
```

<details><summary>Full help</summary>

```text
Usage: wf secret scope-compare [options]

For each CI scope (ci-open, ci-deploy), list the registry keys, the keys the
scope's vault project holds, the ones it lacks, a hash of each name list, and a
keyed hash (HMAC-SHA256 of the key name and value under the nonce) of every
value held. Run it on two runner kinds with the same --nonce and compare the
JSON: equal output means the same keys and the same values, and a stale or
divergent value shows as a different hash. Prints JSON and never a value.
Exits 1 when a scope lacks a registry key, except a key that only deploy groups list as optional (listed as missingOptional). The nonce is printed, so use it
for high-entropy values only (tokens, URLs with a signature).

Options:
  --json            accepted; the output is always JSON
  --nonce <text>    the key to hash with, at least 16 characters (default: a
                    random one for this run, printed in the output)
  --backend <name>  override the active backend (only: bitwarden)
  -h, --help        display help for command
```

</details>

### `wf secret rotate-login`

Write the Codex login a CI run left back to the vault (CODEX_OAUTH_JSON_B64 for codex, CODEX_CI_OAUTH_JSON_B64 for codex-ci), with the CI deploy credential, and only that key. The file must be a ChatGPT login (tokens.access_token and tokens.refresh_token) of the account the vault holds; an unchanged refresh token writes nothing, and no value is ever printed.

Usage: `wf secret rotate-login [options] <codex|codex-ci>`

| Option | Meaning |
|---|---|
| `--from <path>` | the auth.json the run left |

Examples:

```sh
wf secret rotate-login codex --from "$f"
wf secret rotate-login codex-ci --from "$f"
```

<details><summary>Full help</summary>

```text
Usage: wf secret rotate-login [options] <codex|codex-ci>

Write the Codex login a CI run left back to the vault (CODEX_OAUTH_JSON_B64 for
codex, CODEX_CI_OAUTH_JSON_B64 for codex-ci), with the CI deploy credential, and
only that key. The file must be a ChatGPT login (tokens.access_token and
tokens.refresh_token) of the account the vault holds; an unchanged refresh
token writes nothing, and no value is ever printed.

Options:
  --from <path>  the auth.json the run left
  -h, --help     display help for command
```

</details>

### `wf secret scope-check`

Check the keys each CI job asks for against the scope of each key, from the workflow files and clis/secrets/src/data/job-scopes.json. An open job may ask for ci-open and public keys; a deploy job also for ci-deploy; no job for a vm key. Prints JSON (ok, a line per job, all violations) and never a value. Exits 1 on any violation.

Usage: `wf secret scope-check [options]`

| Option | Meaning |
|---|---|
| `--json` | accepted; the output is always JSON |
| `--workflows <dir>` | the workflow files to read (default .github/workflows) |
| `--jobs <file>` | the job classes to use (default job-scopes.json) |

Examples:

```sh
wf secret scope-check --json
```

<details><summary>Full help</summary>

```text
Usage: wf secret scope-check [options]

Check the keys each CI job asks for against the scope of each key, from the
workflow files (the groups its `wf secret ... --for <group>` lines resolve and
the registry keys they name) and clis/secrets/src/data/job-scopes.json (each
job's class, open or deploy, and the keys no step names, such as a deploy
leg's group). An open job may ask for ci-open and public keys; a deploy job
also for ci-deploy; no job for a vm key. Prints JSON (ok, a line per job with
its class, the keys it asks for with their scope, and its violations, then
all violations) and never a value. Exits 1 on any violation.

Options:
  --json              accepted; the output is always JSON
  --workflows <dir>   the workflow files to read (default .github/workflows)
  --jobs <file>       the job classes to use (default job-scopes.json)
  -h, --help          display help for command
```

</details>


### `wf secret set`

Store secret (reads from stdin if value omitted) — macOS backend only

Usage: `wf secret set [options] <KEY> [value]`

Examples:

```sh
wf secret set BWS_ADMIN_ACCESS_TOKEN
```

<details><summary>Full help</summary>

```text
Usage: wf secret set [options] <KEY> [value]

Store secret (reads from stdin if value omitted) — macOS backend only

Options:
  -h, --help  display help for command
```

</details>

### `wf secret sync-env`

Resolve keys (or --for <app>) through the active backend and write a .env — the deploy-time replacement for hand-editing .env over SSH

Usage: `wf secret sync-env [options] [keys...]`

| Option | Meaning |
|---|---|
| `--for <app>` | named key group, e.g. leetcode-backend, remote-chat-agent, leetcode-auth-cookie-capture, vm-gateway, vnc-auth-session,
                    vm-jobs, reporting-service, oracle-terraform |
| `--backend <name>` | macos &#124; bitwarden |
| `--out <file>` | write to this file instead of stdout |
| `--base <file>` | non-secret base to merge under the resolved secrets (default: .env.defaults in cwd if present) |
| `--reveal` | without --out, print REAL secret values to stdout instead of a redacted preview -- only at a real terminal you trust, never in a script or agent session (see docs/solutions/security/sync-env-stdout-redaction.md) |

Examples:

```sh
wf secret sync-env --for vnc-auth-session
wf secret sync-env --base .env.defaults
wf secret sync-env --for vnc-auth-session --backend bitwarden
```

<details><summary>Full help</summary>

```text
Usage: wf secret sync-env [options] [keys...]

Resolve keys (or --for <app>) through the active backend and write a .env — the
deploy-time replacement for hand-editing .env over SSH

Options:
  --for <app>       named key group, e.g. leetcode-backend, remote-chat-agent,
                    leetcode-auth-cookie-capture, vm-gateway, vnc-auth-session,
                    vm-ops-api, agent-shell, vm-jobs, reporting-service,
                    oracle-terraform
  --backend <name>  only: bitwarden
  --out <file>      write to this file instead of stdout
  --base <file>     non-secret base to merge under the resolved secrets
                    (default: .env.defaults in cwd if present)
  --reveal          without --out, print REAL secret values to stdout instead of
                    a redacted preview -- only at a real terminal you trust,
                    never in a script or agent session (see
                    docs/solutions/security/sync-env-stdout-redaction.md)
  -h, --help        display help for command
```

</details>

### `wf secret update`

Replace an EXISTING vault secret's value in place, keeping its key, note, project and id — the rotation path, and how a `--placeholder` secret gets filled in. Refuses if the key is not already in the vault. DRY RUN unless --apply

Usage: `wf secret update [options] <KEY>`

| Option | Meaning |
|---|---|
| `--value <value>` | the new value |
| `--value-stdin` | read the new value from stdin — keeps it out of argv (visible to `ps`) and shell history |
| `--apply` | actually write it (default is a dry run that changes nothing) |

Examples:

```sh
wf secret update BETTERSTACK_API_TOKEN --value-stdin --apply
wf secret update --apply
```

<details><summary>Full help</summary>

```text
Usage: wf secret update [options] <KEY>

Replace an EXISTING vault secret's value in place, keeping its key, note,
project and id — the rotation path, and how a `--placeholder` secret gets filled
in. Refuses if the key is not already in the vault. DRY RUN unless --apply

Options:
  --value <value>  the new value
  --value-stdin    read the new value from stdin — keeps it out of argv (visible
                   to `ps`) and shell history
  --apply          actually write it (default is a dry run that changes nothing)
  -h, --help       display help for command
```

</details>

## ship

### `wf ship`

Build and push the images of an app, point an app's `latest` at a tag, or publish the app to Expo. Nothing here deploys.

Usage: `wf ship <command> [options]`

<details><summary>Full help</summary>

```text
Usage: wf ship <command> [options]

Build and push the images of an app, point an app's `latest` at a tag, or publish the app to Expo. Nothing here deploys:
CI builds and pushes every image of a push to dev on a GitHub-hosted runner (`wf ship build`), and the Mac and Azure RCA test
targets pull those images by commit.

Commands:
  build [options] <app>   Build and push the images of an app on a tag
  promote <app>           Point the app's images' latest at --tag
  eas [options]           Publish the app to Expo as an EAS Update
```

</details>

### `wf ship eas`

Publish the app to Expo as an EAS Update (frontend/mla-tamagui's publish:eas script). Needs EXPO_TOKEN from the vault. EXPO_PUBLIC_* variables in the environment are baked into the published bundle.

Usage: `wf ship eas [options]`

| Option | Meaning |
|---|---|
| `--branch <branch>` | EAS branch to publish to (default: the current git branch) |
| `--initial-route <route>` | Route the update opens on (default: /) |
| `--message <message>` | Update message (default: the last commit subject) |
| `--platform <platform>` | all \| ios \| android: one update group for those platforms (default: the script's own, ios) |
| `--pointer` | Also store the summary as the branch's latest update, which the e2e tests load (CI's publish only: they refuse an update without the lab flag, backend hosts and token CI bakes in, or whose baked tailnet names have moved) |
| `--latest` | Publish nothing: print the update the branch pointer names (CI's last publish; --branch defaults to dev) as {branch, commit, group, platforms, link}; exit 1 with {ok:false, error, next} when none is stored |
| `--frontend <name>` | Frontend package to publish (default: mla-tamagui) |

Examples:

```sh
wf ship eas --initial-route /your-route
wf ship eas --latest
wf ship eas --platform all --branch dev --pointer --message "$(git log -1 --format=%s "$GITHUB_SHA")"
```

<details><summary>Full help</summary>

```text
Usage: wf ship eas [options]

Publish the app to Expo as an EAS Update (frontend/mla-tamagui's publish:eas
script). Needs EXPO_TOKEN from the vault. EXPO_PUBLIC_* variables in the
environment are baked into the published bundle.

Options:
  --branch <branch>          EAS branch to publish to (default: the current git
                             branch)
  --initial-route <route>    Route the update opens on (default: /)
  --message <message>        Update message (default: the last commit subject)
  --platform <platform>      all | ios | android: one update group for those
                             platforms (default: the script's own, ios)
  --pointer                  Also store the summary as the branch's latest
                             update, which the e2e tests load (CI's publish
                             only: they refuse an update without the lab flag,
                             backend hosts and token CI bakes in, or whose baked
                             tailnet names have moved)
  --latest                   Publish nothing: print the update the branch pointer
                             names (CI's last publish; --branch defaults to dev)
                             as {branch, commit, group, platforms, link}; exit 1
                             with {ok:false, error, next} when none is stored
  --frontend <name>          Frontend package to publish (default: mla-tamagui)
  -h, --help                 display help for command

Output: one JSON line on stdout {published, branch, initialRoute, commit, group,
platform, platforms[], env[], hosts[], memory {peakRssMb}, timing {exportS,
uploadS, servedS}, link, maps {uploaded, base, files[] | error}, served
{platform, runtimeVersion, url, status, s | error}, pointers {summary, latest |
error}}. env holds the names (never the values) of the EXPO_PUBLIC_* variables
the bundle baked in, hosts the hosts their URLs name. peakRssMb is the largest
process the publish ran. servedS is the seconds after the upload until
u.expo.dev serves the group's manifest to a device of that platform (android
when the group has it; WF_EAS_UPDATES_URL overrides the host, and
WF_EAS_SERVED_TIMEOUT_S the 120 s it waits). The line is stored in the
verification bucket as verification/eas-updates/<group>/summary.json and, with
--pointer, as verification/eas-updates/latest-<branch>.json.
Exit 1 when the publish fails (the tail of its output on stderr) or, with
--pointer, when latest-<branch>.json was not stored (it still names an earlier
update); 2 on a bad option.
```

</details>

### `wf ship build`

Build the images of an app and its sidecar images with the docker CLI against whatever DOCKER_HOST names, and push them to docker.io/nuesslerm

Usage: `wf ship build [options] <app>`

| Option | Meaning |
|---|---|
| `--tag <tag>` | Docker tag to push (required) |
| `--ref <ref>` | Commit of this checkout to hash and label the images with (default HEAD) |
| `--platform <p>` | Target platform (default linux/arm64, what the VM runs) |
| `--cache-push` | Also export the layer cache to the registry (docker.io/nuesslerm/<image>:buildcache, mode=max); every build reads it. CI sets it on a push to dev only |
| `--images` | Print {"app","images":[...]} (empty for an app with no image) and exit: no credential, no docker call |

<details><summary>Full help</summary>

```text
Usage: wf ship build [options] <app>

Build the images of an app, and the sidecar images its compose pulls on the same
tag, with the docker CLI against whatever DOCKER_HOST names, and push them to
docker.io/nuesslerm. In CI that is the local
daemon of the hosted runner (the build-image action). It touches no deployed service. An image whose input hash (inputs-<hash>) is already in the registry is
re-tagged for the commit, never rebuilt. Prints one JSON line:
{"app","tag","commit","images":[{"image","ref","reused","pushed"}]}.
DOCKERHUB_TOKEN (and DOCKERHUB_USERNAME, default nuesslerm) are read from the
environment and given to `docker login` on stdin; they are never printed.
A failed build (a registry 504 on a base image) is run again, up to 4 attempts
with 15 s, 30 s, 45 s backoff; only the last attempt's failure fails the verb.

Options:
  --tag <tag>        Docker tag for the image (required)
  --ref <ref>        Commit of this checkout to hash and label the images with
                     (default HEAD)
  --platform <p>     Target platform (default linux/arm64, what the VM runs)
  --cache-push       Also export the layer cache to the registry
                     (docker.io/nuesslerm/<image>:buildcache, mode=max); every
                     build reads it. CI sets it on a push to dev only
  --no-push          Build every image from scratch and push nothing: no tag,
                     no cache export, no re-tag of an image whose hash the
                     registry holds. The GitHub-hosted twin of the CI uses it
                     to time the builds without shipping (its images are x64)
  --load             Load each built image into the selected Docker engine.
                     Reports "loaded":true. Uses the local builder and cache.
                     No Docker Hub login, registry cache, or push.
  --fresh            Rebuild every image with no layer cache or hash reuse
                     (a commit tag `[cache:no]` sets it in CI)
  --images           Print {"app","images":[...]} (empty for an app with no image)
                     and exit: no credential, no docker call
  -h, --help         display help for command
```

</details>

### `wf ship promote`

Point `latest` of every image of an app at a tag, registry to registry, with the docker CLI against whatever DOCKER_HOST names

Usage: `wf ship promote [options] <app>`

| Option | Meaning |
|---|---|
| `--tag <tag>` | Tag whose manifest `latest` gets (required), e.g. sha-<8> |

<details><summary>Full help</summary>

```
Usage: wf ship promote [options] <app>

Point `latest` of every image of an app (the same list `wf ship build` pushes) at
--tag, registry to registry: `docker buildx imagetools create -t
docker.io/nuesslerm/<image>:latest docker.io/nuesslerm/<image>:<tag>`, against
whatever DOCKER_HOST names. It touches no deployed service, so it runs from a CI job.
Prints one JSON line: {"app","tag","images":[{"image","latest","from"}]}.
DOCKERHUB_TOKEN (and DOCKERHUB_USERNAME, default nuesslerm) are read from the
environment and given to `docker login` on stdin; they are never printed.

Options:
  --tag <tag>        Tag whose manifest `latest` gets (required), e.g. sha-<8>
  -h, --help         display help for command
```

</details>

## test

### `wf t3`

A server that speaks the T3 Code client protocol (orchestration protocol 2, T3

Usage: `wf t3 [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf t3 [options] [command]

A server that speaks the T3 Code client protocol (orchestration protocol 2, T3
Code v0.1.6), so the T3 apps can pair with it. Phase 1 of
docs/plans/t3-parity/plan.md: pairing, the environment and config, the shell and
thread streams, and thread and project lifecycle commands. Every other RPC
answers a declared failure {_tag: "UnsupportedOperationError", method}.

This is the separate binary t3-serve: `wf t3 ...` runs `t3-serve t3 ...` in its place,
found beside wf, else on PATH, so a change here rebuilds t3-serve and not wf.

State lives in --state-dir (SQLite, mode 0600): the event log with one global
sequence, command receipts, and the pairing codes, bearer tokens and tickets,
each stored only as a SHA-256 hash. A secret is never logged; the only place one
is printed is the code `wf t3 pair` mints. Two `serve` on one state directory
are not supported; `pair` may run while `serve` does.

Every verb prints one JSON object on stdout and never prompts. A failure prints
{ok: false, error, next} and exits 1; a malformed line exits 2. Server events go
to stderr as logfmt lines with static names (oauth.exchange.ok|refused,
ws.upgrade.refused, ws.opened, rpc.denied, rpc.unsupported, rpc.command.refused).

Options:
  -h, --help                  display help for command

Commands:
  serve [options]             Run the server (default 127.0.0.1:3774)
  pair [options]              Mint a one-time pairing code and its URL
  status [--pid <pid>]        List running local T3 servers
  stop [--pid <pid>]          Gracefully stop running local T3 servers
  help [command]              display help for command
```

</details>

### `wf t3 status`

```text
Usage: wf t3 status [--pid <pid>]

Report local t3-serve processes owned by the current account. The JSON
includes whether a process is active, each PID, listening addresses when lsof
is available, and whether the known macOS launch agent is loaded.
Exit 0 for an empty or populated report.
```

### `wf t3 stop`

```text
Usage: wf t3 stop [--pid <pid>]

Request graceful shutdown of local t3-serve processes owned by the current
account and wait up to 15 seconds for exit. Unload the known macOS launch agent
when selected. Use --pid to stop one instance.
Exit 0 when the selected processes are gone, including if none were running.
Exit 1 if shutdown is incomplete.
```

### `wf orca-serve status`

```text
Usage: wf orca-serve status [--pid <pid>]

Report local orca-serve processes owned by the current account. The JSON
includes whether a process is active, each PID, listening addresses when lsof
is available, and whether the known macOS launch agent is loaded.
Exit 0 for an empty or populated report.
```

### `wf orca-serve stop`

```text
Usage: wf orca-serve stop [--pid <pid>]

Request graceful shutdown of local orca-serve processes owned by the current
account and wait up to 15 seconds for exit. Unload the known macOS launch agent
when selected. Use --pid to stop one instance.
Exit 0 when the selected processes are gone, including if none were running.
Exit 1 if shutdown is incomplete.
```

### `wf conductor-serve status`

```text
Usage: wf conductor-serve status [--pid <pid>]

Report local conductor-serve processes owned by the current account. The JSON
includes whether a process is active, each PID, listening addresses when lsof
is available, and whether the known macOS launch agent is loaded.
Exit 0 for an empty or populated report.
```

### `wf conductor-serve stop`

```text
Usage: wf conductor-serve stop [--pid <pid>]

Request graceful shutdown of local conductor-serve processes owned by the current
account and wait up to 15 seconds for exit. Unload the known macOS launch agent
when selected. Use --pid to stop one instance.
Exit 0 when the selected processes are gone, including if none were running.
Exit 1 if shutdown is incomplete.
```

### `wf t3 serve`

Run the T3-compatible server until it is stopped. HTTP and the WebSocket share

Usage: `wf t3 serve [options]`

<details><summary>Full help</summary>

```text
Usage: wf t3 serve [options]

Run the T3-compatible server until it is stopped. HTTP and the WebSocket share
one port (default 3774) on --bind (default 127.0.0.1; the deployment binds the
tailnet address, never a LAN or public one).

HTTP: GET /.well-known/t3/environment (descriptor, orchestrationProtocolVersion 2),
GET /api/auth/session, POST /oauth/token (RFC 8693 token exchange, form-encoded:
grant_type=urn:ietf:params:oauth:grant-type:token-exchange, subject_token=<code>;
answers a 30-day bearer token with permissions, legacy scopes and scope),
POST /api/auth/websocket-ticket[/rpc|media] (Bearer; a 5-minute single-use ticket),
GET /ws?orchestrationProtocol=2&wsTicket=<ticket>. A missing or other protocol
answers 426 before any authentication; a bad, spent or expired ticket answers 401;
a bad pairing code answers 401 {code: "auth_invalid"} whatever the reason (the
reason is in the log).
GET /api/orchestration/threads/<threadId>/transcript ({threadId, title, updatedAt,
items}) and GET /api/orchestration/threads/<threadId>/history?cursor=<cursor>
[&view=conversation] ({snapshotSequence, items, nextCursor, hasMoreHistory}; at most
75 rows older than the cursor, then follow nextCursor until it is null). Items are
projected rows {position, visibility, sourceThreadId, sourceItemId, item}. Both need
the header x-t3-orchestration-protocol: 2 (426 without it) and a bearer with
orchestration:read; refusals are {_tag, code, reason, traceId}, the trace id also in
the log: 401 EnvironmentAuthInvalidError (missing_credential|invalid_credential),
403 EnvironmentScopeRequiredError, 404 EnvironmentResourceNotFoundError
(thread_not_found), 400 EnvironmentRequestInvalidError (invalid_history_cursor,
thread_transcript_too_large over 50 MiB). view=work, deferWork, compactIds and
throughEntryId are ignored.

RPCs (Effect RPC JSON framing, ack-paced streams): subscribeServerConfig,
server.getConfig, server.probe, subscribeServerLifecycle,
orchestration.subscribeShell, orchestration.subscribeThread,
orchestration.getThreadProjection, orchestration.dispatchCommand (thread.create,
thread.archive, thread.unarchive, thread.delete, thread.metadata.update; idempotent
by commandId), orchestration.launchThread and projects.mutate
(project.create|update|archive|delete). Each RPC needs the scopes of its group; a
session without them gets EnvironmentAuthorizationError. A tag in no group is the
defect "Unknown request tag: <tag>"; a known tag this server does not build fails
with UnsupportedOperationError {method}.

orchestration.launchThread creates the thread (or, with reuseExistingThread, takes
over an empty one) and dispatches initialMessage under <commandId>:initial-message;
it answers {threadId, projection, resumed, sequence}. A retry with the same
commandId writes nothing and answers resumed: true on the same thread, also when
the first launch named no threadId. workspaceStrategy root and existing_worktree
run the turn in the project root or that worktree. Not built, refused with
OrchestrationV2ThreadLaunchError {commandId, projectId, message}: worktree (a new
worktree from baseRef) and initialMessage.attachments. generateTitle and the
message's context are ignored; the title is used as given.

projects.mutate project.delete refuses a project that still has threads, active
or archived, with ProjectMutationError "Project <id> is not empty."; with force:
true it deletes them first. Every other refusal of projects.mutate is
ProjectMutationError "Failed to mutate project." (the reason is in the log).
A subscription with afterSequence replays when the client is at most 1000 events
behind, else sends a fresh snapshot.

The provider list is one provider, rca, with models from --catalog (a JSON array
of {slug, name}), else the T3_MODELS variable (slug=Name,slug=Name), else one
default.

With --rca-url (http://host:port) turns and project files go through the rca
service's agent API (/agent/v1/socket), opened with the device bearer in
T3_RCA_BEARER (wf rca bearers mint --label t3); the service secret is not
used. A message starts a turn (thread.create, turn.start, thread.subscribe on
agent.threads) and the thread's events become its messages, tool calls and run;
history and transcript reads first catch the thread up from thread.history, and
a run a restart left running is followed again at startup (one that never
reached rca fails). The turn runs in --rca-workspace, whose executor (wf exec
serve) is where the files are: projects.listEntries and projects.readFile are
file.list and file.read there, so a project's root is a path under that
executor's root, and a worktree is recorded but does not move the turn.
projects.writeFile and filesystem.browse answer an error (plan milestone M6)
until rca serves file.write and file.browse (the files.edit group); rca is not
asked. Thread metadata, pins, modes and projects stay in this server's own
store. serve checks service.status first and exits 1 when rca speaks another
protocol or lacks a group serve uses (agent.threads, files, service).
Without --rca-url nothing executes.

Output: one JSON line when it listens:
  {ok, event: "listening", address, port, environmentId, stateDir,
   orchestrationProtocolVersion}
then it runs. ok is false, with exit 1, when it cannot listen or open the store.

With --traffic-dir, the listening line includes trafficSocket. Follow it with
wf rca traffic --serve t3 using the same directory.

Options:
  --bind <address>     interface to listen on (T3_BIND; default 127.0.0.1)
  --port <n>           port (T3_PORT; default 3774; 0 picks a free one)
  --state-dir <dir>    store directory (T3_STATE_DIR; default ~/.local/share/t3-compat)
  --label <text>       environment label shown by the app (T3_LABEL; default rca)
  --catalog <file>     model catalog JSON (T3_CATALOG_FILE)
  --rca-url <url>      the rca service, http://host:port (T3_RCA_URL)
  --rca-workspace <id> the rca workspace turns and files act in (T3_RCA_WORKSPACE)
  --traffic-dir <dir>  create a new private directory for the optional traffic socket
  -h, --help           display help for command

Environment only (no option):
  T3_GUEST_HOST        the public address guest links point at; unset or empty,
                       guestShare.create answers connect_unavailable, so guest
                       links are off (they also need the guestSharingEnabled setting)
```

</details>

### `wf t3 pair`

Mint a one-time pairing code: 12 characters of 23456789ABCDEFGHJKLMNPQRSTUVWXYZ,

Usage: `wf t3 pair [options]`

<details><summary>Full help</summary>

```text
Usage: wf t3 pair [options]

Mint a one-time pairing code: 12 characters of 23456789ABCDEFGHJKLMNPQRSTUVWXYZ,
valid 5 minutes (--ttl) and redeemable once, and print the pairing URL
<base>/pair#token=<code> the T3 app opens or scans. It writes only the code's hash
to the state directory, so it works while `serve` runs. The code in the output
is the only copy: it is not logged and cannot be read back from the store.

The code is exchanged for a 30-day bearer token whose scopes are the ones given
here. Without --scope the narrowest set that lets the phone work:
orchestration:read, orchestration:operate, terminal:read, terminal:operate,
filesystem:read, filesystem:write. The other scopes (settings:write,
providers:manage, environment:maintain, preview:operate, diagnostics:read,
source-control:write, review:write, access:read, access:write, relay:read,
relay:write) only by flag.

Output: one JSON object on stdout:
  {ok, url, code, baseUrl, expiresAt, ttlSeconds, scopes, label, environmentId}
expiresAt is an ISO instant. ok is false, with exit 1, when a scope is not one of
the 17 or the store cannot be written (error and next say which).

Options:
  --base-url <url>     where the server is reached (T3_BASE_URL; default http://127.0.0.1:3774)
  --ttl <seconds>      how long the code is valid (default 300)
  --scope <list>       comma-separated scopes, repeatable; replaces the default set
  --label <text>       name of the paired client in the store (default "wf t3 pair")
  --state-dir <dir>    store directory (T3_STATE_DIR; default ~/.local/share/t3-compat)
  -h, --help           display help for command
```

</details>

### `wf test`

The browser and device tests: scripted Lua tests in e2e/<name>.lua. `wf run` runs every other test.
`wf test deployed` checks deployed services and their expected revisions.

Usage: `wf test [options] <run|deployed|prepare|backends|publish|results|goldens|ios-visual|prepare-ios> [args]`

Examples:

```sh
wf test prepare --web
wf test run --all
wf test run editor-typing --platform browser
wf test run editor-typing -- --update-goldens
wf test publish .agents/tmp/runs/<run-dir>
wf test backends up
```

<details><summary>Full help</summary>

```text
Usage: wf test [options] <run|deployed|prepare|backends|publish|results|goldens|ios-visual|prepare-ios> [args]

The browser and device tests are Lua scripts in e2e/<name>.lua. To test a package, use `wf run <package> test`.

Actions:
  prepare-ios [--device UDID]  verify the selected iPhone 17 simulator, iOS 27.0 and Expo Go 58.0.7. With no selector, provision a fresh hosted device.
  prepare-ios --build-input   build the XCTest accessibility and keyboard helper and print its xctestrun path before timing journeys.
  prepare-ios --device UDID --orientation portrait|landscape-left|landscape-right   rotate a simulator with an active XCTest session.
  prepare-ios --device UDID --reduce-motion on|off   switch the simulator's Reduce Motion; relaunch the app (open-link with relaunch) to apply it.
  prepare-ios --device UDID --status-bar fixed|live   fix the clock at 9:41 with full signal and battery, so two pictures of one screen match, or show the real one again.
  prepare-ios --stop-automation UDID [--shutdown]   close the automation session for the selected simulator and optionally shut down that simulator.
  prepare-ios --fresh NAME --apps-from DEVICE [--app BUNDLE]... [--scheme SCHEME=BUNDLE]... [--reset BUNDLE]... [--clear-keychain]
                         a simulator of its own for one piece of work: DEVICE's model and runtime, with the named apps copied from it
                         (DEVICE is only read). A simulator of that name is used again and gets the apps it lacks. --scheme approves
                         an app's link scheme, so open-link meets no system prompt; --reset installs an app anew.
                         --clear-keychain removes all keychain entries only on the disposable target.
                         Prints {device, udid, model, runtime, created, appsFrom, apps, schemes, clearedKeychain?}.
  prepare-ios --fresh NAME --expo-go
                         prepare a named local simulator with the pinned, checksum-verified Expo Go and the exp scheme.
  ios-visual <name> --device <udid> --expect <testID> [--update-goldens] [--out <dir>]
                         capture the selected iOS simulator with idb and compare to docs/runbooks/goldens/ios/.
                         Requires the testID on screen. Ignores the status bar and any --ignore left,top,right,bottom
                         rectangles. Writes actual and, on a mismatch, expected and diff PNGs. Use --update-goldens to record an intentional baseline.
                         With --reference <png>, always writes a diff and scores unmasked pixels. Use --exact and --max-diff-ratio 0.05
                         for 95% exact agreement. --capture <png> replaces --device and --expect for a recorded frame.
  run --performance [--db <file>] [--profile <name>] [--send] [--merge <file> | --catalog | --report <html> | --prune [--keep-days <n>] [--keep-runs <n>] | --serve [--host <addr>] [--port <n>] | --check-screens]
                         Measure Orca and T3 integration workloads, or import CI history.
  run [test...]          run the named tests, --all, or those a change reaches (--changed [--base <ref>]), one after another
                         in this process; [--platform android|ios|browser] [--sha S] [--out DIR] [--serial S] [--device iOS-UDID] [--case name] [-- <test flags>]. A test whose header has
                         `units: k=v; k=v k2=v2` runs once per unit, its pairs handed to the script as --env (keeps each run
                         short). An Android run loads the EAS Update CI published on branch dev (`against: update`;
                         latest-dev.json from the run's eas-pointer dir, else eas/latest-dev.json in refs/wf/state; base exp://u.expo.dev/<projectId>/group/<group>/--, which a cold
                         start opens bare). A test whose `against:` is not its harness's target is refused before anything runs,
                         naming the header line that fixes it. An Android run is an error, never a fall back to a dev server, when
                         WF_EAS_UPDATE_RESULT
                         (how this push's eas-update job ended) says failure or cancelled, when the pointer does not name this
                         push's commit after a success, or, when this push published none (skipped, or empty on a dispatch), when the
                         app's package graph changed since the pointer's commit, or
                         when the update has no Android build, does not open on /, or lacks the baked lab flag, backend and agent
                         hosts and backend token, or when EAS does not serve its group to an Android device (the manifest is asked
                         when the pointer saw no 200), or when a tailnet name it baked in is no longer what `wf vm net resolve`
                         answers; each error names the next step (re-run the CI run so its eas-update job publishes: a `wf ship eas`
                         by hand lacks what CI bakes in). The app is started cold once per update group,
                         again when the group changes and after a unit that did not pass. A browser run
                         (`against: export`) gets the web export of the tree, served on loopback by this
                         command at /mla-tamagui (`wf test prepare --web` builds it; one that is missing or older than the tree is an error that
                         names it). Each run is under the test's `timeout:` (SIGTERM, a 60 s grace for the
                         report and the recording, then SIGKILL). Each run is
                         `wf <platform> test <script>`; the flags after `--` go to every one as given (--update-goldens,
                         --logpoint file:line[:condition], which is browser only: an Android run refuses it);
                         WF_TEST_PUBLISH=1 publishes each run as a bundle. Prints one line per run and then the summary;
                         exit 0 only when every run passed.
  deployed [<package>...] [--sha S]
                         build the tests that look at what is deployed (a saved build is replayed) and run them against the live
                         services, every time. Each is told in WF_EXPECTED_REVISIONS which commit its service should run. By hand
                         only: hosted CI cannot reach the services.
  prepare --web [--force]
                         build the web export the browser e2e tests run against, from the tree as it is: `wf run
                         mla-tamagui:export:web` in frontend/mla-tamagui/dist with source maps (the debugger's logpoints and stacks
                         resolve to original lines) and the EXPO_PUBLIC_* values of the environment baked in (CI sets the backend hosts and
                         token), stamped with a hash of the app inputs it was built from: the app, its libraries and
                         every workspace package the lockfile links it to, tests and docs aside (wf-export.json). An export in place with
                         the same inputs, baked values and flags is kept (an EAS Update exports into the same dist and replaces it);
                         --force builds anyway. Prints {ok, reused, dir, sha, inputs, builtAt, buildS, baked, flags, memory}: baked shows
                         plain URLs and flags as they are and anything else as set:<8 hex of its hash>, memory is the build's largest
                         process; or {ok: false, error, next}. `wf test run` refuses
                         an export whose inputs differ from the tree's; a run's result names the baked keys and a digest, never the values.
  backends up [--only traces,stt,rca-service,rca-exec,leetcode-backend,agent-desktop] [--no-build] [--wait <s>] [--dir <dir>] [--rca-port <n>] [--leetcode-port <n>] [--stt-port <n>] [--traces-port <n>]
  backends down [--dir <dir>]
                         the services the e2e tests need, on this machine, so no test reaches a deployed one. up builds rca-service
                         and leetcode-backend-rs the way `wf run` does, so a build of the same sources is restored (RCA_SERVICE_BIN or
                         LEETCODE_BACKEND_BIN names a prebuilt one, --no-build takes what is there), starts each detached in its own process group
                         on a free loopback port (or --rca-port / --leetcode-port) with secrets made for this run, waits up to --wait (default 60) s for
                         its GET /health, and prints {ok, dir, backends:[{name, url, host, port, pid, health, bin, log, env}]} (start order: traces, stt, rca-service, rca-exec, leetcode-backend); env is
                         what a test or an app export is pointed at it with (RCA_HOST, RCA_PORT, CHAT_AGENT_API_SECRET, WF_TAILNET_SOCKS, SECRETS_BACKEND,
                         EXPO_PUBLIC_AGENT_BASE_URL; EXPO_PUBLIC_LEETCODE_BACKEND_BASE_URL and _TOKEN; E2E_LEETCODE_BEARER names the token instead of a random one, for an update baked before the backend started). rca-service answers asks and runs opencode only through an executor (RCA_ASK_EXECUTOR=e2e): a bare up starts none of those below; --only
                         names them. traces is the span receiver of `wf --performance`: every backend started after it sends its spans there, an app built with
                         its EXPO_PUBLIC_TRACE_LOOPBACK_URL does too, and they are in <dir>/traces.sqlite (its entry's db; `wf ci db traces` counts them) once down ran. rca-exec is `rca-exec serve` (RCA_EXEC_BIN names a prebuilt one) attached to the rca-service started before it as workspace e2e,
                         rooted at that service's home, with OPENCODE_GO_API_KEY of the caller's environment as its only key (given to the child alone, never printed or written; a missing one fails
                         naming it), ready when it prints attached; stt is the faster-whisper sidecar (STT_SERVER names the script, STT_PYTHON the python that has its
                         requirements, STT_MODEL the model, default tiny.en), started before rca-service, which gets its STT_URL. agent-desktop is a desktop a phone pairs with: the chain of clis/t3-serve/examples/chain.rs
                         (t3-serve over an rca service and executor of its own, AGENT_DESKTOP_BIN names a built one), whose Claude answers every
                         message with one fixed text, so a chat needs no model. It picks its port, keeps the caller's environment (up builds what
                         T3_SERVE_BIN, RCA_SERVICE_BIN and RCA_EXEC_BIN do not name), and its entry adds mint (the command that
                         mints a pairing link: add --base-url <url>) and reply (the text its agent answers). The same
                         JSON is the state file <dir>/backends.json (default .agents/tmp/e2e-backends, mode 0600: it holds the secrets) with each log
                         beside it. A backend that ends or does not answer stops the ones already started and prints {ok: false, error, next}, exit 1; a second
                         up while they run is refused. down stops each recorded process that is still the program that was started (SIGTERM to its group,
                         SIGKILL after 5 s) and prints {ok, dir, stopped:[{name, pid, how: term|kill|gone}]}; with nothing running it is ok and stops none
  publish <dir>          write one run as a run bundle to <out>/<runId>/ (--out, else WF_TEST_RUNS_DIR, else $RUNNER_TEMP/test-runs;
                         CI uploads it as an Actions artifact) and post its test_runs row with the bundle's report as report_path:
                         Recorded Reader, RCA and CMLA scripts also get rca.html with synchronized video and timings.
                         Add rca.json for service spans. Open <out>/rca.html to switch between replays.
                         <dir> is a harness run's test output dir (report.json), a flow report dir (.flow-report) or an e2e run dir
                         (result.json). bundle.json (schema 1) lists every file's path in the bundle, report {html,json},
                         screenshots[], recordings[], debug, timing, traces[] (the method-hit traces, trace.json, of an
                         integration chain: `wf mimic coverage --traces` reads them), metrics, and the run's screen, warning
                         count and timingSummary. `cache`
                         is what the build-cache shim did in the runs that stopped in the last 15 minutes and no bundle carried yet:
                         {runs, hits, misses, puts, skipped, requests, bytes, degraded, latencyMs: {get, put, exists: {n, sumMs, avgMs, maxMs}}}, null when none did.
                         verification/test-runs/index.json lists the newest 500 runs (read through the public URL and merged,
                         never replaced). --no-record skips the row; --ran-on <host> names the runner (default WF_SITE or the
                         hostname). Prints {runId, base, bundle, report, cache,
                         files, bytes, index, recorded}.
  results                read what publish wrote; runs nothing. --query "<terms>" filters the test_runs table and the bundle
                         index, joined on runId (index runs first, completed from their row; table runs the index no longer
                         holds follow). Terms, space-separated: test=<name> unit=<k=v pairs> platform= sha=<prefix> verdict=
                         screen= runId=, any other key=value matches that --env (chunk=3), comparisons on numbers
                         (durationS>60, warnings>0, wallS<=60, timing.setup>10, timing.get_element.p95>1 in seconds, where find reads the
                         same row; = != > >= < <=),
                         a comma lists alternatives (test=editor-typing,voice-edit), newest (one run per test, unit and
                         platform), units (keeps only the runs of the current units of the focused tests the test and platform terms
                         reach, and adds {test, unit, platform, missing: true} for each such unit no selected run covers), since=<30m|6h|2d|1w|2026-10-16>, limit=<n>.
                         Equality terms on verdict, platform, sha, test and the since window go to the table as its filter.
                         --json prints {query, sources {index: ok|absent|failed: .., table: ok|disabled: ..|failed: ..},
                         runs:[{runId, test, unit, platform, sha, verdict, durationS, publishedAt, screen, warnings,
                         recordings, screenshots, readBack, wallS, phases, byVerb, timing, report, bundle, args, inIndex,
                         inTable, ts?, ranOn?}]}, newest first; without it one line per run. Exit 1 only when the index read
                         failed and the table gave nothing.
  goldens <runId|bundle URL> [--goldens-dir DIR]
                         make a published run's named screenshots (its shots/<name>.png and sidecar .json) the goldens of its
                         harness, in DIR (default docs/runbooks/goldens/<harness>/): --update-goldens for a run that happened on
                         CI, to review and commit. Prints {ok, run, platform, dir, goldens[], written[]}; exit 1 with error and
                         next when the bundle cannot be read or holds no named screenshot.

Test-run rows: publish is the only writer. Each published run posts one row to TEST_RUNS_ORDS_BASE_URL as health_rpt
(HEALTH_REPORTS_ORDS_PASSWORD, user HEALTH_REPORTS_ORDS_USER), read from the environment and wf's .env files only.
Posting never changes an exit code: an unset URL or a failed post is one `source=test-metrics msg="test run row not
posted" reason=disabled|failed` log line. `wf test device`, `wf test metrics` and `wf test record` are gone and say so.

An e2e test is a Lua file whose first lines are a header:
  --[[---
  platform: android            (or browser)
  against: update              (the EAS Update CI published: android) | export (a web export: browser) |
                               android=update, browser=export (none: update for android, export for browser)
  timeout: 180                 (seconds, default 180)
  units: problem=two-sum; problem=valid-palindrome
  focus: true
  ---]]
A Lua file without one is a helper. Focus alone decides what CI runs: every focused test runs on every push (--changed),
and only focused tests run at all (--all, or by name); focus the tests you work on and unfocus the rest.

JSON: run: one {"unit","verdict","durationS","bundle","note"} per run, then {"ok","sha","out","units":[{test, args, verdict,
note, next?, durationS, timing {wallS, byVerb}, report, recording[], bundle, base,
updateGroup, updateCommit (update units), export {dir, sha, inputs, builtAt, buildS, baked} (browser units), attempt, dir,
logTail}], "warms":[{the cold starts, one run each, with the same target fields}]}
(also written to <out>/summary.json).
```

</details>

## vm

### `wf vm`

The VM's neighbours: BetterStack logs and the tailnet.

Usage: `wf vm [options] [command]`

<details><summary>Full help</summary>

```text
Usage: wf vm [options] [command]

The VM's neighbours: BetterStack logs and the tailnet

Options:
  -h, --help             display help for command

Commands:
  logs [options]         Recent BetterStack log lines (default: last 10m of the
                         backend source), optionally for one service
  net                    Tailnet devices and the auth key
  help [command]         display help for command
```

</details>

### `wf vm logs`

Recent BetterStack log lines (default: last 10m of the backend source), optionally for one service

Usage: `wf vm logs [options]`

| Option | Meaning |
|---|---|
| `--service <name>` | Only rows tagged with this service name |
| `--since <duration>` | Look back this far: e.g. 30s, 5m, 1h, 2d (default 10m) |
| `--level <level>` | Minimum level: debug&#124;info&#124;warn&#124;error |
| `--module <name>` | Filter to a single module |
| `--grep <substring>` | Substring match on the message (case-insensitive) |
| `--limit <n>` | Max rows to return (default 200) |
| `--source <name>` | BetterStack source: backend (every backend service + wf itself) &#124; mobile (published EAS bundles). Default backend |

Examples:

```sh
wf vm logs --since 10m --level error --grep watchdog.recreated
wf vm logs --since 15m --grep watchdog.recreated
wf vm logs --service leetcode-backend
```

<details><summary>Full help</summary>

```text
Usage: wf vm logs [options]

Recent BetterStack log lines (default: last 10m of the backend source),
optionally for one service

Options:
  --service <name>    Only rows tagged with this service name
  --since <duration>  Look back this far: e.g. 30s, 5m, 1h, 2d (default 10m)
  --level <level>     Minimum level: debug|info|warn|error
  --module <name>     Filter to a single module
  --grep <substring>  Substring match on the message (case-insensitive)
  --limit <n>         Max rows to return (default 200)
  --source <name>     BetterStack source: backend (every backend service + wf
                      itself) | mobile (published EAS bundles). Default backend
  -h, --help          display help for command
```

</details>

### `wf vm net`

Tailnet device + auth-key management

Usage: `wf vm net [options] [command]`

Examples:

```sh
wf vm net auth-key-status $ARGS 2>&1
wf vm net --help
```

<details><summary>Full help</summary>

```text
Usage: wf vm net [options] [command]

Tailnet device + auth-key management

Options:
  -h, --help                   display help for command

Commands:
  device                       Tailnet device records: list, retire
  up [options]                 Join this machine to the tailnet (starts
                               tailscaled if stopped). Idempotent — safe to
                               re-run
  auth-key                     TS_VM_AUTH_KEY: status (how long it has left;
                               exits non-zero when rotation is due), rotate
                               (before Tailscale’s 90-day cap expires it)
  resolve <name...>            The name each tailnet host answers to now (the
                               base name or its -1 .. -5 drift), as JSON
  help [command]               display help for command
```

</details>

#### `wf vm net auth-key`

Rotate TS_VM_AUTH_KEY before Tailscale’s 90-day cap expires it

Usage: `wf vm net auth-key [options] <action>`

| Option | Meaning |
|---|---|
| `--apply` | actually mint and store the new key (default is a dry run) |
| `--expiry-days <n>` | key lifetime, max 90 (default 90) |

Examples:

```sh
wf vm net auth-key rotate --apply
wf vm net auth-key rotate
```

<details><summary>Full help</summary>

```text
Usage: wf vm net auth-key [options] <action>

Rotate TS_VM_AUTH_KEY before Tailscale’s 90-day cap expires it

Arguments:
  action             rotate

Options:
  --apply            actually mint and store the new key (default is a dry run)
  --expiry-days <n>  key lifetime, max 90 (default 90)
  -h, --help         display help for command
```

</details>

#### `wf vm net auth-key status`

Report how long TS_VM_AUTH_KEY has left; exits non-zero when rotation is due (read-only)

Usage: `wf vm net auth-key status [options]`

| Option | Meaning |
|---|---|
| `--warn-days <n>` | days-remaining threshold (default 14) |

Examples:

```sh
wf vm net auth-key status
```

<details><summary>Full help</summary>

```text
Usage: wf vm net auth-key status [options]

Report how long TS_VM_AUTH_KEY has left; exits non-zero when rotation is due
(read-only)

Options:
  --warn-days <n>  days-remaining threshold (default 14)
  -h, --help       display help for command
```

</details>

#### `wf vm net device`

Tailnet device records

Usage: `wf vm net device [options] [command]`

Examples:

```sh
wf vm net device list
wf vm net device retire <name>
```

<details><summary>Full help</summary>

```text
Usage: wf vm net device [options] [command]

Tailnet device records

Options:
  -h, --help        display help for command

Commands:
  list [options]    Show every tailnet device with its staleness verdict,
                    flagging collision-suffixed names
  retire [options]  Delete stale device records so the next node can claim the
                    bare hostname vm-gateway expects. DRY RUN unless --apply
  help [command]    display help for command
```

</details>

#### `wf vm net device list`

Show every tailnet device with its staleness verdict, flagging collision-suffixed names

Usage: `wf vm net device list [options]`

| Option | Meaning |
|---|---|
| `--stale-minutes <n>` | offline longer than this counts as stale (default 10) |

Examples:

```sh
wf vm net device list
```

<details><summary>Full help</summary>

```text
Usage: wf vm net device list [options]

Show every tailnet device with its staleness verdict, flagging
collision-suffixed names

Options:
  --stale-minutes <n>  offline longer than this counts as stale (default 10)
  -h, --help           display help for command
```

</details>

#### `wf vm net device retire`

Delete stale device records so the next node can claim the bare hostname vm-gateway expects. DRY RUN unless --apply

Usage: `wf vm net device retire [options]`

| Option | Meaning |
|---|---|
| `--apply` | actually delete (default is a dry run that changes nothing) |
| `--stale-minutes <n>` | offline longer than this counts as stale (default 10) |
| `--name <name...>` | restrict to these device short-names |
| `--force` | also delete ONLINE devices holding a collision-suffixed name (evicts a live node) |
| `--replaced-vm` | delete every tagged VM node record whatever its age (the selection the recreate uses; sandbox-agent is spared) |

Examples:

```sh
wf vm net device retire --name vm-ops-api-heavy-3 --force --apply
wf vm net device retire --dry-run
wf vm net device retire --apply
```

<details><summary>Full help</summary>

```text
Usage: wf vm net device retire [options]

Delete stale device records so the next node can claim the bare hostname
vm-gateway expects. DRY RUN unless --apply

Options:
  --apply              actually delete (default is a dry run that changes
                       nothing)
  --stale-minutes <n>  offline longer than this counts as stale (default 10)
  --name <name...>     restrict to these device short-names
  --force              also delete ONLINE devices holding a collision-suffixed
                       name (evicts a live node)
  -h, --help           display help for command
```

</details>

#### `wf vm net resolve`

The name each tailnet host answers to now: the base name, else the first of `<name>-1` .. `<name>-5` that resolves (a name drifts to a suffix while a stale record holds it). Resolves through this machine's resolver, so run it where MagicDNS answers (a VM app, a machine on the tailnet).

Usage: `wf vm net resolve [options] <name...>`

Examples:

```sh
hosts=$(wf vm net resolve leetcode-backend-prod remote-chat-agent-prod)
```

<details><summary>Full help</summary>

```text
Usage: wf vm net resolve [options] <name...>

The name each tailnet host answers to now: the base name, else the first of
<name>-1 .. <name>-5 that resolves (a name drifts to a suffix while a stale
record holds it). Resolves through this machine's resolver, so run it where
MagicDNS answers (a VM app, a machine on the tailnet).

Options:
  -h, --help  display help for command

Output: one JSON line {"<name>": "<the name that resolves>" | null, ...}.
Exit 1 when a name has none (named on stderr), 0 otherwise.

Example:
  wf vm net resolve leetcode-backend-prod remote-chat-agent-prod
```

</details>

#### `wf vm net up`

Join this machine to the tailnet (starts tailscaled if stopped). Idempotent — safe to re-run

Usage: `wf vm net up [options]`

| Option | Meaning |
|---|---|
| `--hostname <name>` | tailnet hostname to claim (default: sandbox-agent) |
| `--backend <name>` | secrets backend for TS_VM_AUTH_KEY (default: bitwarden off macOS) |

Examples:

```sh
wf vm net up failed (VM services unreachable
```

<details><summary>Full help</summary>

```text
Usage: wf vm net up [options]

Join this machine to the tailnet (starts tailscaled if stopped). Idempotent —
safe to re-run

Options:
  --hostname <name>  tailnet hostname to claim (default: sandbox-agent)
  --backend <name>   secrets backend for TS_VM_AUTH_KEY (default: bitwarden off
                     macOS)
  -h, --help         display help for command
```

</details>
