# Test an Electron app offscreen on macOS

Electron can paint a `BrowserWindow` into a bitmap while the window is hidden. A harness connected to Chromium DevTools Protocol (CDP) can inspect that renderer, send browser input, and capture screenshots or video. This works with the renderer inside a running Electron app. The Conductor trial ran in a logged-in macOS session. Native file pickers, system menus, and Keychain prompts sit outside the renderer and need their own test setup. [Electron offscreen rendering](https://www.electronjs.org/docs/latest/tutorial/offscreen-rendering)

## Decide what to reproduce

| Goal | What to verify on the target app |
| --- | --- |
| Make a disposable copy for UI testing | A supported test build or an authorized copy can launch with its own profile. CDP exposes the target window, and the harness can list controls, act on one, and observe the changed state. |
| Replay a journey offline | Identify what the renderer calls through preload and IPC, what the main process does locally, and what goes to a companion process or an API. Choose a boundary you can configure and capture with synthetic data. Replay the journey with that upstream stopped and verify both the visible result and the absence of unmatched requests or upstream connections. |
| Build an independent implementation | Pick the workflows to reproduce. Specify their inputs, visible outcomes, and side effects from the reference run. Implement those workflows with your own UI and assets, and check the behavior against the same scenarios. |

The offscreen window setup is reusable across Electron apps that expose the target `BrowserWindow`. The launcher patch, isolated storage paths, and backend fixtures depend on the app and version. A renderer may depend on preload APIs, native helpers, or remote session state to do more than show its first screen. Discover those dependencies with one representative action before investing in a larger test suite. [Electron process model](https://www.electronjs.org/docs/latest/tutorial/process-model)

## Prepare a reusable test copy

1. Pin the app version and hash the source bundle components that matter, including its ASAR and any native companion you depend on. If you maintain the app, put the offscreen option in a test build from source. For an installed app you can test, copy the entire bundle into a disposable directory and give it a separate profile and native data directory. Use a synthetic account and a scratch repository for journeys that write data.
2. Find the main-process code that creates the target `BrowserWindow`. In offscreen mode use `show: false`, `webPreferences.offscreen: true`, and `webPreferences.backgroundThrottling: false`. Skip any callback that normally shows the window. Check saved window state and any other paths that could reveal it. Listen for the first `paint` event and save `window.isVisible()` and the bitmap dimensions as evidence. [BrowserWindow API](https://www.electronjs.org/docs/latest/api/browser-window)
3. For a packaged test copy, extract and repack `Contents/Resources/app.asar` with a pinned `@electron/asar`. Preserve the app's unpacked resources and native dependencies. If the app enables ASAR integrity, stamp the hash of the new ASAR **header** into the corresponding `ElectronAsarIntegrity` entry in `Contents/Info.plist`. Sign and verify the copied bundle. The Conductor launcher uses a local ad-hoc signature. Each app can have its own entitlement, library-validation, platform, and packaging requirements. If those requirements prevent the copy from launching, use a source-built or vendor-provided test build. [ASAR tool](https://github.com/electron/asar) · [ASAR integrity](https://www.electronjs.org/docs/latest/tutorial/asar-integrity) · [Electron code signing](https://www.electronjs.org/docs/latest/tutorial/code-signing)
4. Start CDP on an ephemeral loopback port and attach the browser harness with `wf browser test journey.lua --cdp-endpoint http://127.0.0.1:<port>`. Verify a real page by inspecting its elements, performing a harmless input, and decoding a screenshot or video frame. Check that Electron reported a hidden window that painted. If the journey depends on a native companion or an account API, qualify those endpoints separately with the same fixture data.
5. Save the report and recording. Check them for credentials and personal data before sharing. Stop the launcher and its children, remove the worktrees created by the test with `git worktree remove`, and verify the remaining worktrees and branch refs. Remove the disposable app and profile after retaining the evidence.

## Turn a reference journey into an offline test

1. Pick one workflow and write its visible assertions before recording. List the renderer elements, act on a control, then list elements again to verify the change. Start with a small flow such as reopening a fixture chat before testing workspace creation or streaming.
2. Save the starting state of the disposable renderer profile, native data, and scratch repository. Use the same initial state for record and replay. Use synthetic account data and stub any account API the flow needs. A renderer can also read or write files, run Git, or start native helpers outside the network connection. Inventory those operations and decide which to keep local to the fixture.
3. Record at the first configurable boundary that covers the workflow. Conductor uses a loopback WebSocket for its native companion. Capture initialization and shutdown as well as the interaction itself. For streams, preserve the order and timing of messages and which request starts the stream.
4. Replace variable paths and IDs with fixture values where needed. Keep paths, generated IDs, and their later references consistent across requests and replies. Keep raw captures private. Check what the cassette actually stores, including shell output and response payloads, before publishing it.
5. Restore the snapshot, stop the reference backend, and repeat the same UI assertions against replay. Require zero protocol mismatches, zero upstream connections, and the expected visible state. Check local side effects separately where the renderer still uses the filesystem or Git.

For a restart journey, record the cold launch separately using the profile left by the first leg. Keep recording through the workspace and feature readiness checks, then immediately replay the same restart with the upstream stopped. Check the first unmatched request in the replay report. If the stock recording lacks that request, capture its real stock reply. If it already contains the request, compare the payload and fixture path bindings before recording again.

For the pinned Conductor harness, set `fixture` to a prepared private fixture directory, `journey` to its Lua scenario, and `out` to a new output root. Save the fixture snapshot before running the reference. For signed-in scenarios pass the same `--account-listener 127.0.0.1:<port>` for a synthetic account stub in both commands.

~~~sh
mkdir -p "$out"

wf mimic electron conductor run reference "$fixture" "$journey" \
  --offscreen --record-set "$out/cassette" --out "$out/reference" \
  > "$out/reference.json"
jq -e '.ok and .recorded.ok and (.recorded.failures == [])' "$out/reference.json"
wf mimic verify "$out/cassette"

# Restore the fixture snapshot here before running replay.
wf mimic electron conductor run replay "$fixture" "$journey" \
  --offscreen --set "$out/cassette" --out "$out/replay" \
  > "$out/replay.json"
jq -e '.ok and (.nativePort == null) and
  (.replay.mismatchCount == 0) and (.replay.upstreamConnections == 0)' "$out/replay.json"
~~~

On macOS, `--transparent` routes the fixture through a temporary PF lease and requires the Mimic loopback helper. Set it up before your first transparent run.

```sh
wf mimic setup
```

Setup asks for administrator authentication once, installs both root-owned helpers in `/Library/PrivilegedHelperTools`, and grants your account passwordless access to those exact helpers. Transparent runs use the loopback helper without relying on the sudo cache. Use `wf mimic conductor setup-transparent` if you only need the desktop helper.

The native Conductor CI workflow currently uses explicit routing. For a transparent CI leg, add `wf mimic conductor setup-transparent --noninteractive` after building Mimic on the macOS runner. Use `sudo -n -k /usr/bin/python3 -I /Library/PrivilegedHelperTools/wf-mimic-loopback.py </dev/null` to check that the helper starts and releases its loopback alias without cached credentials.

During recording, the address in `transparent.appEndpoint` is the original address chosen by the native companion. Mimic listens at `transparent.proxyEndpoint` and uses a separate loopback source address for its connections back to the companion. Replay and mapper use a reserved app-facing loopback port. In replay, also require `nativePort` to be null and `replay.upstreamConnections` to be zero. The lease removes the temporary redirect and source address when the launcher closes its pipe or the lease expires.

The Codex recovery fixtures extend the same disposable seed with approvals, a blocking question, or a mid-stream disconnect. From the repository root, put the directory containing the built `wf` and `wf-mimic` binaries on `PATH`.

```sh
recovery=clis/conductor-serve/tests/fixtures/conductor/codex-recovery/run.py
python3 "$recovery" decisions pair "$seed/profile" "$seed/conductor-fixture" "$out/decisions-pair"
python3 "$recovery" decisions mapper "$seed" "$binaries" "$binaries/rca-service" "$out/decisions-mapper"
python3 "$recovery" reconnect pair "$seed/profile" "$seed/conductor-fixture" "$out/reconnect-pair"
python3 "$recovery" reconnect mapper "$seed" "$binaries" "$binaries/rca-service" "$out/reconnect-mapper"
```

The relay holds the replacement socket until the provider emits the outage item. Stock and offline show the first and final items. The RCA mapper resumes from its last delivered sequence, delivers the outage item once before the final item, and restores all three items after restart.

### Same-user parallel replay qualification

The direct Codex goal and Goal picker journeys matched their serial input sequences when two offline workers ran together. The concurrent recordings are `run-9e3ad313fdad1240` and `run-64f4db9dccbb2ea0`. Both finished with zero mismatches, upstream connections or provider turns. The corresponding RCA workers passed the same scripted and restart sequences as their serial controls and each kept one provider turn in its own thread. The four RCA reports are `run-bd3ce7576771a504`, `run-dd1dd958fc667cc7`, `run-c62deeb62d6911ed` and `run-36761479809768da`.

A third worker deliberately waited for an element that never appeared. Its supervisor timed it out after 20 seconds. The direct and Goal picker workers still passed with zero mismatches or upstream connections. Sampled process-tree peak RSS ranged from 1.35 to 1.62 GiB per worker. The held profile was removed, all sampled worker processes exited, and all checked app and proxy listeners closed. The successful sibling recordings are `run-d8a2540f4783dc68` and `run-e1521e741b6085c6`. The held worker's report is `run-df881b62b06e9cb5`. This trial used separate disposable profiles and ports under one user. The isolated pool comparison requires two provisioned accounts.

### Transparent routing qualification

The 4 December 2026 Mac qualification on Conductor 0.101.2 preserved the native companion's announced port while keeping Mimic on a separate port. A disposable upstream received two HTTP requests and one WebSocket exchange through the recorder. Offline replay returned all three with zero mismatches and zero upstream connections. An unrelated loopback listener stayed direct, and the original route was restored after normal exit, timeout, and killing the launcher.

The desktop composer scenario passed on stock Conductor and in offline replay with 19 browser steps each. The native companion was stopped during replay. The same fixture passed against the local RCA adapter with 21 steps and passed three more checks after reopening. The cassette file verification and all four video decodes passed. The local bundles are `run-457a59afdd97b865` for stock, `run-4882915c6e34cdbf` for replay, and `run-01eb3625cabf3ef0` and `run-0f7f2a735da4d8ec` for RCA.

HTTPS was tested separately in approved loopback fixtures using Mimic's explicit TLS proxy. All seven TLS flow tests passed, including TLS WebSocket capture and offline replay.

If a replayed reply contains a path the app must open locally, use `--reply-path <fixture-path=local-path>` on replay and mask that local path in matching requests. For a synthetic HTTP origin, use `--reply-path <fixture-path=http://127.0.0.1:port>` and mask the same origin. Remove only the trial worktrees before restoring the fixture or deleting it.

Conductor 0.101.2 passed this record-and-replay pattern for workspace creation, chat creation, a streamed turn, and reopening history. All four used the real Electron renderer with the native companion stopped on replay. The streaming scenario showed two items separately after Send, and workspace creation checked the checkout against its pinned Git commit. See the B3 evidence in [issue #108](https://github.com/nuesslerm/mobile-learning-app/issues/108).

## Test artifact sharing locally

The pinned artifact sharing UI reads its API origin from the `roundhouse_client_url_override` setting. Seed that setting in the disposable profile with the loopback fixture URL before starting the renderer. The launcher’s `--account-listener` configures the separate sign-in origin.

Use locally published synthetic artifact versions and a loopback service that handles the synthetic token exchange and the share endpoints. Verify the selected version’s HTML in each upload, the returned link at the clipboard and opener bridges, and deletion of that same share on Unpublish. Keep clipboard and opener capture inside the fixture. The C3 artifact-sharing evidence is in [issue #108](https://github.com/nuesslerm/mobile-learning-app/issues/108).

## Run the pinned Conductor smoke

The [Mimic Electron launcher](../../clis/mimic/cli/src/electron/launcher.py) verifies the pinned bundle, stages and signs the disposable copy, and runs its browser journey. The [Conductor profile](../../clis/mimic/cli/src/conductor/profile.py) defines the 0.101.2 pin and its isolated state. Node loads the [profile patch](../../clis/mimic/cli/src/conductor/patch.cjs) and its helper from source files before the launcher repacks the archive. Existing `wf mimic conductor` commands still work. A fixture prepared by an earlier launcher needs to be prepared again for `--offscreen`.

The offscreen fixture reports main-process startup failures and exhausted native-server recovery in the CLI JSON and exits. A visible fixture uses Conductor’s normal dialogs. Give each proxy launch its own readiness file so a later run can only read the current listener. The Conductor profile ends its replay and mapper port bridge when the backend acknowledges shutdown. Prepare a fresh fixture after updating the launcher so Electron can persist renderer state before process-group cleanup.

The launcher is embedded in the separate `wf-mimic` executable. If a local release build predates the offscreen cache fix, rebuild it from current `dev` with `cargo build --manifest-path clis/Cargo.toml --locked --release -p wf-mimic --bin wf-mimic`. The current launcher disables Chromium’s GPU shader disk cache for offscreen sessions. The fixture launcher fails the run if Electron exits unexpectedly, even after the browser assertions pass. If macOS displays a crash alert, check the executable path and timestamp in Diagnostic Reports. Stop fixture runs when a new report appears. Leave the installed Conductor process running and use the rebuilt CLI with a prepared fixture after investigating the report.

~~~sh
scratch=$(mktemp -d /tmp/wf-conductor-offscreen.XXXXXX)
cat > "$scratch/sign-in.lua" <<'LUA'
device:assert_visible({text = "Sign up"}, {timeout = 20000})
LUA

wf mimic electron conductor prepare "$scratch/app"
wf mimic electron conductor run reference "$scratch/app" "$scratch/sign-in.lua" \
  --offscreen --out "$scratch/run" > "$scratch/result.json"

jq -e '.ok and .offscreen.offscreen and (.offscreen.windowVisible == false)' \
  "$scratch/result.json"
~~~

The launcher reports the paint evidence under `offscreen` and saves `report.json`, `report.html`, and `run.mp4` under the output directory. The local smokes showed Conductor’s sign-in page and used CDP to tap Home in a synthetic account. Both runs painted and recorded at 1400×800 with the Electron window hidden. The native backend also started separately and answered a SQLite URI request without launching Electron. [Issue #108](https://github.com/nuesslerm/mobile-learning-app/issues/108)

## Replay the fresh-workspace chat controls

From the repository root on the Mac, prepare a synthetic account and repository from the pinned app. The seed command verifies the sign-in entry point before adding a local Git repository and a synthetic account token. Both commands need new output directories.

~~~sh
python3 clis/conductor-serve/tests/fixtures/conductor/chat-window-seed.py "$out/seed"
python3 clis/conductor-serve/tests/fixtures/conductor/chat-window-replay.py \
  "$out/seed/profile" "$out/seed/conductor-fixture" "$out/chat-window"
~~~

The fixture copies the seed separately for reference and replay, records the stock chat-window controls, verifies the cassette, and replays it with the native companion absent. Both disposable launches omit the host SSH socket so recorded local shell commands can match their replay requests. Reference setup includes the observed read-only Xcode license check. On replay, the fixture creates one linked worktree at the live path after Mimic accepts the workspace insert. It retains the recorded Git metadata basename so the renderer's local Git watcher sees the expected directory. The fixture removes its worktrees when each run ends.

The command writes both launcher results, the cassette, and the harness reports and recordings. Success requires all renderer assertions, zero proxy mismatches, and zero upstream connections. [Stock chat inventory](../plans/conductor-desktop-rca/chat-window-inventory.md)

## Read the hosted Conductor recordings

Push to `dev` with `[mimic-fuzz]` in the tip commit’s subject or body to start the [standalone Mimic workflow](../../.github/workflows/native-conductor-recordings.yml). The tagged commit can include changes. To record the current tree again from an up-to-date `dev` with an empty index:

```sh
git commit --allow-empty -m '[mimic-fuzz]'
git push origin dev
```

Before the first verified workspace-chat pair, the fuzz trigger uses one GitHub-hosted Mac to record the scripted baseline and agent attempt on separate copies of the fixture, then starts discovery if both reach the requested outcome. Once a pair is verified, `[mimic-fuzz]` runs the three discovery seeds. Use `[mimic-parity]` for stock headed capture and the scripted record/replay and mapper jobs. Include both markers to request both sets of jobs. It downloads the pinned arm64 0.101.2 archive and verifies the archive checksum before the fixture launcher verifies the app signature and component hashes. The job starts from a synthetic account and repository.

For the workspace-chat task, open `comparison.json` in the `workspace-chat-attempts` artifact. Each attempt links its starting fixture, input trace, video and independent workspace/chat outcome when available. For a single workspace, compare `outcome.json`’s observed `intendedTargetBranch` and Git `checkoutHead` with the branch and commit in the attempt manifest. The active-chat and checkout observations are recorded independently of the branch verdict. Follow its `cassette.path` inside `workspace-chat-cassettes` to inspect the recorded exchanges. When both cassettes pass verification, `additionalAgentCommands` lists newly observed command names and `exchangeComparison` lists changed interaction IDs from `wf mimic diff`. Compare the two input traces and videos to determine which UI actions account for a difference. A task can fail and still produce a verified recording.

After a verified workspace-chat pair, the agent explores the synthetic workspace and chat controls for up to 20 minutes. At each decision it reads a fresh harness snapshot and the actions already recorded on that screen. It can revisit a known control to reach an unexplored branch. When the only eligible action is Back, Home, Close, Cancel or Escape, the harness takes it directly and marks the decision in the report. If the discovery planner times out after 30 seconds, the harness selects an eligible control, rechecks it against the current screen, and marks the action as `planner-timeout-fallback`. The workspace-creation feasibility task still requires its planner. A dead end ends the recording segment and starts another from a clean fixture. If navigation still shows a loading status without usable controls after eight seconds, the attempt retains its recording and input trace. The session can restore the seed and try another control. The original tap remains eligible until the harness sees its destination. Two segments without new coverage end the session early. A fresh seed that shows a known, exhausted starting screen can stop after one observation. If the agent requests a reset before taking any action on a seed with available choices, it gets one more decision on the same screen. Confirming the reset ends the session with `planner-stopped-at-seed`. The comparison lists the remaining controls under `deferredScreens` for a later run.

Once a prior run has published the verified pair for this fixture version, the next tagged push starts three discovery jobs on separate Macs. Their starting states are an empty repository view, a workspace with two open chat tabs, and a workspace with one open chat and one closed chat in history. Each reset restores that job’s starting state. The latter two jobs publish artifacts with the suffixes `-open-tabs` and `-closed-history`. Each job imports coverage for its own seed. All three start with the commands captured by the verified workspace-chat pair, so an exchange already seen during feasibility does not count as a newly discovered command.

Open `session.json` in `desktop-discovery-segments` to find each segment's attempt ID. Its directory contains the agent decisions with elapsed times, input trace, video and independent workspace outcome. The index links its verified Mimic cassette. For a repeated UI route, `previousRecording` points to the first recorded route. When the verified cassette content hash also matches, `previousCapture` points to the original capture of that variant. A verified journey can have screen transitions and zero recorded exchanges. The separate `desktop-discovery-coverage-*` artifact maps screen transitions to the originating run, attempt and step. Subsequent runs on the same fixture import this small index, including coverage from overlapping runs, and reuse the verified paired baseline. Discovery reads button labels, tooltip titles and visible navigation icons such as the tab strip’s plus. It taps controls by their current harness ref and uses Escape to dismiss open menus and dialogs. It checks the current snapshot before sending each input and counts discarded stale decisions in the report. Text entry and file selection have separate scripted coverage.

Open `desktop-discovery-comparison` after the three jobs to compare captures by flow, ordered UI route, and verified Mimic content hash. The `flowTotals` entry counts distinct routes and route/cassette-hash combinations once across all seeds. Its new counts exclude matches in any imported seed index. A different hash on a familiar route counts as a new recording variant. Each entry points to its artifact, attempt, cassette and available video, input trace and decisions. Follow `previousRecording` to the first occurrence of a repeated route, or `previousCapture` to the earlier recording with matching cassette content. A route can have several hashes when traffic differs. Each seed reports verified browser inputs, new transitions, new command names, and the number of visible controls left to try. For a session that found its starting screen exhausted, expand `exhaustedScreens[].recordedActions` to trace each known outcome to its originating run, attempt and action number. Missing seeds and attempts without a classified route remain visible in the report.

The headed stock job publishes its sign-in video and `status.json` in `native-conductor-stock-headed`. Compare `databaseLocations.beforeLaunch` with `afterSignInObservation` to see where a SQLite database appeared. The two locations are the requested Electron profile and the bundle’s Application Support directory under the runner’s home. Stock 0.101.2 assigns Electron’s user data and the native server’s data directory to that Application Support path in its packaged main process. The receipt reads only the SQLite header. A database already present before launch cannot establish where this run created it.

The `native-conductor-chat-recordings` artifact contains the startup, stock reference, offline replay and native queue resume reports and recordings. The queue fixture uses a scripted Codex provider to verify that Stop interrupts the active turn and Resume dispatches one follow-up to the original thread. The same Lua journey then runs offline. Its `queue-resume-replay` bundle shows the paused queue and the response after Resume; the fixture checks for zero replay mismatches, upstream connections and provider turns during replay. The job summary records the replay mismatch and upstream connection counts. The artifact includes allowlisted report fields and video streams. The vendor bundle, fixture profile and raw cassette stay on the runner.

Run `chat-window-replay.py <seed> <repository> <out> --send-and-reopen` to check one disposable Codex turn. The first reply segment must appear on its own before the second. Reopening from Home must show both segments with the original prompt. The command records and verifies the stock cassette, then repeats the journey offline with zero upstream connections and zero provider turns. The default `chat-window-mapper.py` journey covers the matching RCA turn and gateway restart. Add `--terra-default` to check a fresh chat using Terra and verify the model in the scripted provider request.

Run `chat-window-replay.py <seed> <repository> <out> --claude-usage` to compare switching an empty Codex tab to Sonnet in place with opening a separate Sonnet tab from a populated Codex chat. The journey returns to the original Codex transcript, then checks the Sonnet reply and usage. It keeps the original redacted recording and verifies a replay copy seeded with the synthetic organization cache. Use `chat-window-mapper.py <seed> <binaries> <service> <out> --claude-usage` for the RCA and restart legs.

Run `chat-window-replay.py <seed> <repository> <out> --approval-settings` to compare Agents navigation, direct Cursor and OpenCode setup routes, and the saved Codex and Claude approval choices. Both legs keep the same unsent draft and start zero provider turns. Run `chat-window-mapper.py <seed> <binaries> <service> <out> --approval-settings` to verify that the draft and both preferences survive the renderer and gateway restart.

Use `--composer-controls` with both chat-window runners to check the model, Add and Context usage menus, toggle Fast twice, and return from Default models to the original multiline draft. Shift–Enter inserts a line break without sending. The native cassette checks both Fast writes, and the RCA restart checks the original chat and draft.

Use `--claude-controls` with both chat-window runners to verify Sonnet Plan and Default sends, Sonnet's disabled Fast control, and Opus sends with Fast on and off. The stock and RCA fixture providers check the exact prompts and settings. The RCA restart reopens both original chats without starting a turn.

Use `--codex-controls` with both runners to send from Sol after cycling effort, enabling Fast and entering Plan with trusted keyboard shortcuts. The same chat sends again after Fast and Plan are cleared. The fixture checks the two exact settings sequences, the browser checks both replies, and RCA verifies both replies survive restart.

Use `chat-window-replay.py <seed> <repository> <out> --draft-restart` to compare multiline draft persistence on stock and offline, with a second renderer launch in each disposable profile. The seeded workspace and chat IDs stay fixed across modes. The cold stock capture includes reads of both chats, the workspace and the renderer cache. Both offline legs must match with zero upstream connections. The draft stays out of the native cassette.

Run `chat-window-replay.py <seed> <repository> <out> --codex-loadout select` to choose a saved Terra favorite in a Sol chat, or use `--codex-loadout drag-add` to add Terra to a free slot first. The drag uses the browser harness’s Lua `device:drag(start, end)` and appears in the input trace with both coordinates. Use `--codex-loadout shortcut` to send on Sol and then use Control–Command–2 to send on Terra in the same conversation. Use `--codex-loadout remove` to verify Delete and drag-to-remove in one journey with an unsent Sol draft. Use `--codex-loadout replace-model`, `replace-agent`, or `effort-fast` to verify an edit to the original secondary favorite, the kept draft, and provider delivery when the journey sends. Use `--codex-loadout reorder` to move Terra into the default slot, send the fixture prompt in a new Terra chat and confirm the original Sol draft. Use `--codex-loadout share` to reject a cross-origin link and check the successful retry against the disposable loopback account fixture. The opener checks the exact URL and fetches the fixture page inside the renderer. Use the same options on `chat-window-mapper.py <seed> <binaries> <service> <out>` to verify the favorite IDs and the original chat after restart.

Run `chat-window-replay.py <seed> <repository> <out> --composer-attachments` to compare chooser removal and cancellation, external drop cancellation and delivery, short and long text paste, and image preview. The chooser returns two synthetic paths at the dialog boundary. CDP supplies the drag and clipboard data without writing the Mac clipboard. Offline replay restores the synthetic attachment bytes after each recorded copy reply. Use the same flag with `chat-window-mapper.py <seed> <binaries> <service> <out>` to verify all six file payloads in the original chat and reopen them after restart.

Use `--issue-picker github|linear|plain` with the same two runners. GitHub checks repository-scoped search and exact issue and PR numbers. Linear checks team-scoped search, exact issue lookup and branch naming. The plain case checks the disconnected picker and an issue URL pasted as editable text. GitHub and Linear requests use a loopback service with synthetic credentials. Mimic captures issue HTTP separately from the native WebSocket cassette. Offline replay verifies both cassettes with the issue service disabled and restores the synthetic Markdown copies in the disposable workspace.

Use `--linked-context` with both runners to link a workspace from a second repository, then exercise directory selection, cancellation, duplicate selection and unlinking in one chat. The fixture supplies four results at the native directory chooser boundary. The stock and RCA providers check the ordered paths delivered to each turn. The stock cassette also verifies the six acknowledged link changes.

Use `--todo-mention` to send the Todos picker entry from a checkout with one checked and one pending task. The local Git origin supplies the seeded file and the provider verifies its contents. Use `--voice` to compare microphone denial, cancellation with a late callback, and successful dictation. The fixture supplies the speech callbacks without using the Mac microphone. The provider receives only the completed dictation after Send.

Use `--snippets disabled|personal|team` with both runners. The disabled case checks that the effective flag suppresses the picker and its account requests even when the preferences are saved. The personal case creates, edits, inserts and deletes a snippet. The team case adds a read-only entry, explicit ownership selection, Command–Semicolon and completion of an inline keyword that overlaps a personal keyword. A synthetic loopback account owns all snippet state. The provider verifies the exact prompts. RCA reopens the original chat after restart. Stock saves separate native WebSocket and snippet HTTP cassettes. Offline replay consumes every snippet exchange while the original snippet routes are stopped.

Run `chat-window-replay.py <seed> <repository> <out> --file-tree` to capture two mentions of the original README and one dragged attachment across two tabs. The two mentions send the original path. The drag performs separate draft and workspace copies. The provider verifies the file bytes and tab routing. The stock and replay output includes a JSONL receipt for the extra CDP inputs. Run `chat-window-mapper.py <seed> <binaries> <service> <out> --file-tree` for the RCA and restart legs.

Run `chat-window-replay.py <seed> <repository> <out> --terminal-attachment` to capture a `pwd` snapshot from the first terminal while a second terminal is active. The scripted provider verifies the selected file. The driver keeps the original cassette and writes a verified replay copy with bindings for each terminal handle and explicit dependencies for its output. The browser then repeats the attachment and send with the native server stopped. Run `chat-window-mapper.py --terminal-attachment` for the local RCA and restart legs. Add `--current-terminal` to either command to select the active terminal’s full screen snapshot directly from the composer.

Run `chat-window-replay.py <seed> <repository> <out> --queue-scope` for a fresh stock and offline comparison of the two-tab variant. The stock and replay profiles start with the same two chats in a disposable checkout, with name generation disabled. The original chat holds a queued follow-up while the sibling receives a draft. Stop and Resume deliver the original chat's reply, and the sibling retains its draft. Use `chat-window-mapper.py <seed> <binaries> <service> <out> --queue-scope` to check the same outcome, the exact provider dispatch and both chat identities after restarting the gateway. The `--stock-queue-scope` option still runs the original stock journey that creates a workspace from Home.

Use `--steering direct|queued|edit` with both chat-window runners to steer a held Codex turn. The stock cassette must contain one steer with a native acknowledgment, and offline replay must show the exact follow-up and reply with the provider stopped. The RCA provider checks the original thread and turn, then the fixture reopens the same chat after restarting the gateway and checks that the queue stays empty.

Use `--queue-delivery` with both runners to cancel an edit, drag a second message above the first, and let both dispatch in the resulting order. The local fixture resumes streaming after the first enqueue and finishes the held turn after the drag and draft entry. The stock cassette stays intact. The derived replay waits for the enqueue and reorder writes and gives the harness four seconds after the last reorder write to observe the queue and type the draft. RCA checks all three provider turns on one thread and reopens the draft and replies after restart.

Use `--steering keyboard|keyboard-edit` for queue focus, Escape, Backspace, Enter, and Command–Enter. The accompanying keyboard receipts record the trusted presses and selected rows. Both edits in `keyboard-edit` must update the original outbox ID, and the provider must receive the final text in a single steer.

Use `--queue-failure` to seed two failed outbox rows after Stop pauses the queue. The renderer fixture intercepts Copy so the Mac clipboard stays untouched and verifies the exact discarded text. Retry restores the other row to ready while paused. Resume dispatches it once on the original thread. The offline leg uses a 35 ms reply quiet interval through `--settle-ms` so the pending launch configuration can return during Resume.

Use `--plan-approval` on the paired replay and mapper commands to verify the Codex proposal and its approval. Replay holds the implementation until the original approval response is sent. The mapper checks the saved plan Markdown and reopens the original proposal and implementation after RCA restarts.

Use `--plan-handoff` on both commands to verify the unread plan status on Home and the unsent `plan.md` in a new chat. The RCA run checks the original cancel, the copied Markdown and the draft after restart. Use `--plan-handoff-send` to send that attachment explicitly. The provider verifies the copied Markdown on a distinct thread and the RCA restart reopens the reply without another send.

Use `--plan-feedback` on both commands to compare copying a proposal and sending feedback in the original chat. The fixture intercepts the clipboard write, verifies the full Markdown and lets the renderer show its normal copy confirmation. The mapper reopens the revised proposal and verifies the pending approval keeps its original identity.

Run `chat-window-replay.py <seed> <repository> <out> --stock-claude-retry` to capture a failed Sonnet 4.6 turn and recovery through Retry in a disposable chat. The scripted Claude process verifies one failure and one completed retry with the exact original prompt in the same provider session. The command verifies the resulting Mimic cassette.

Use `--agent-retry claude` or `--agent-retry codex` on the paired replay and mapper commands to compare the original error and same-chat Retry. Use `--agent-retry new-chat` for the Codex transcript handoff. That journey checks the unsent attachment in the destination and the error in the original chat. The mapper reopens both outcomes after restarting RCA and checks that reopening starts no provider turn.

Run `chat-window-replay.py <seed> <repository> <out> --stock-claude-queue` for Stop and Resume in an established Sonnet 4.6 chat. The fixture checks one queued delivery and the exact message history in the original chat. The run report also records whether the follow-up used the original provider session.

Run `chat-window-replay.py <seed> <repository> <out> --stock-mcp configured` and repeat in a fresh output directory with `--stock-mcp error`. Both start with an idle Codex chat. The fixture checks the visible MCP popover before and after Refresh, both matching native status replies, and zero provider turns. `outcome.json` records those counts beside the verified cassette and browser recording.

Use `--mcp-status empty|configured|error` with both chat-window runners to compare stock, offline and RCA. Each journey opens MCP servers and forces a refresh. Both replies must match the selected fixture state, with zero provider turns. The RCA run records the reply frames in both legs and waits for the native companion to exit before reopening the same chat.

Run `chat-window-replay.py <seed> <repository> <out> --stock-assistant-fork` to capture a stock assistant reply fork into a new tab. The browser journey confirms the attachment chip and both separate transcripts. The fixture provider verifies the attachment file in the disposable checkout and the receipt verifies two distinct provider threads and chat records. The cassette normalizes generated transcript folder names while retaining the draft parent and filename. Use `chat-window-replay.py <seed> <repository> <out> --assistant-fork` to capture and replay the same journey and verify zero upstream connections and provider turns during replay. Use `chat-window-mapper.py --assistant-fork` for the RCA and restart legs.

## Verify a stock fork from a checkpoint

Copy the checkpoint helpers from the same signed Conductor bundle used to prepare the disposable profile. They belong in the fixture's renderer support directory.

~~~sh
bundled=/Applications/Conductor.app/Contents/Resources/bin
fixture_bin="$fixture/renderer/Library/Application Support/com.conductor.app/bin"
mkdir -p "$fixture_bin"
install -m 0700 "$bundled/checkpointer.sh" "$bundled/git-busy-check.sh" "$fixture_bin"
~~~

Send a scripted turn that changes a synthetic file. Wait for Git to confirm the turn's end ref under `refs/conductor-checkpoints/` before selecting **Fork to new workspace** in the assistant message menu. The completed text and idle composer can appear before the end ref exists. Verify the destination is ready, its worktree contains the checkpointed file, the composer contains a transcript attachment, and the source tab still shows its transcript. [Stock chat inventory](../plans/conductor-desktop-rca/chat-window-inventory.md)

## Run the stock desktop against RCA

Use the same Conductor 0.101.2 pin and synthetic account as the reference capture. In the private fixture, import the scratch repository as `conductor-fixture` and give it a `fixture-target` branch at the recorded commit. Start from an empty workspace list. The [scripted journey](../../clis/conductor-serve/tests/fixtures/conductor/mapper-scripted.lua) creates one workspace with its starter chat, observes the two scripted replies separately, and checks for the workspace setup error. The [reopen journey](../../clis/conductor-serve/tests/fixtures/conductor/mapper-reopened.lua) reopens that conversation after restart.

Run `wf conductor-serve check-schema --database "$fixture/native/conductor.db"` against the prepared fixture. SQLite opens the database read-only and compiles the five SQL forms the mapper recognizes for workspace creation, chat creation, renaming and history. The command returns the verified names or exits with the failing operation and SQLite diagnostic. Add `--inventory` to include ordered SQLite object definitions and migration versions, descriptions and success flags. The tagged parity run publishes this JSON from the disposable seed as `native-conductor-schema-0.101.2`.

1. Start a disposable RCA service and attach the real `rca-exec` on the Mac to the scratch repository. Set its `--worktree-base` to the same Conductor workspace parent directory under the fixture renderer profile. Put the scripted Codex executable first on the executor's path for this journey. Verify the executor attached before launching the renderer.
2. Start the pinned native companion with private data, config and log directories. Set `CONDUCTOR_APP_ORIGIN` to the URL of the same loopback account stub passed to `--account-listener`. Pass the `native-server-bootstrap-v1` bearer on stdin and use its announced port. Keep both bearers in the process environment and out of reports. The mapper forwards local desktop operations to this companion, and RCA owns creation of the Git checkout. The companion verifies the existing checkout during the desktop's setup step.
3. Point the renderer at the gateway with the commands below. Keep the RCA store, gateway SQLite state, renderer profile, native data and scratch checkout between the scripted and reopen runs. Restart the native process and gateway with the same stores. The companion exits normally when the renderer disconnects, so start it again before reconnecting.
4. Confirm one RCA checkout at the fixture commit, one mapped chat, one provider turn, and the prompt and both replies after restart. Run the [real-agent scenario](../../clis/conductor-serve/tests/fixtures/conductor/mapper-real.lua) separately in a fresh fixture with an authorized Codex login. It asks for a fixed synthetic marker and checks that the assistant's reply appears in the renderer.

~~~sh
# native and rca are loopback host:port addresses. The gateway prints its listen address.
wf conductor-serve serve --native "$native" --rca "$rca" \
  --project "$project_id" --repository "$executor_workspace" --state "$mapper_state"
~~~

~~~sh
journeys=clis/conductor-serve/tests/fixtures/conductor
wf mimic electron conductor run mapper "$fixture" "$journeys/mapper-scripted.lua" \
  --listener "$gateway" --account-listener "$account" --offscreen \
  --prepare-js "$journeys/workspace-chat.js" --out "$out/mapper-scripted"

# Restart the native companion and gateway before continuing.
wf mimic electron conductor run mapper "$fixture" "$journeys/mapper-reopened.lua" \
  --listener "$gateway" --account-listener "$account" --offscreen \
  --prepare-js "$journeys/workspace-chat.js" --out "$out/mapper-reopened"
~~~

Run wire conformance against a fresh mapper and RCA fixture initialized to the recorded starting state. Use `wf mimic verify "$contract_set" --files` before `wf mimic proxy check "$contract_set" --addr "$gateway"`. Supply `--bind-env` for the recorded workspace path and workspace and chat IDs when the set declares fixture aliases. The qualified set checks bootstrap, workspace and chat creation, the ordered turn and populated history. It normalizes generated identities, and the integration tests verify the actual refs and retry behavior. A changed history reply should yield a difference at the reply's content.

Scan report files and recordings for credentials, account details and host paths before publishing the sanitized bundle with `wf test publish`. Stop the renderer, gateway, native companion, executor and service, and remove the trial worktrees with `git worktree remove`. Verify the original repository's worktree list before deleting the fixture. The [desktop evidence in C2](https://github.com/nuesslerm/mobile-learning-app/issues/108) lists the reports, recordings, and hosted checks.
