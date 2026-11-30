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

## Run the pinned Conductor smoke

The [Conductor launcher](../../clis/mimic/cli/src/conductor/launcher.py) checks the installed 0.101.2 bundle, copies it, applies the version-specific changes to `main.cjs`, repacks the archive, and verifies the signature on the copy. A fixture prepared by an earlier launcher needs to be prepared again for `--offscreen`.

~~~sh
scratch=$(mktemp -d /tmp/wf-conductor-offscreen.XXXXXX)
cat > "$scratch/sign-in.lua" <<'LUA'
device:assert_visible({text = "Sign up"}, {timeout = 20000})
LUA

wf mimic conductor prepare "$scratch/app"
wf mimic conductor run reference "$scratch/app" "$scratch/sign-in.lua" \
  --offscreen --out "$scratch/run" > "$scratch/result.json"

jq -e '.ok and .offscreen.offscreen and (.offscreen.windowVisible == false)' \
  "$scratch/result.json"
~~~

The launcher reports the paint evidence under `offscreen` and saves `report.json`, `report.html`, and `run.mp4` under the output directory. The local smokes showed Conductor’s sign-in page and used CDP to tap Home in a synthetic account. Both runs painted and recorded at 1400×800 with the Electron window hidden. The native backend also started separately and answered a SQLite URI request without launching Electron. [Issue #108](https://github.com/nuesslerm/mobile-learning-app/issues/108)
