# Buoy: getting the app and the MCP connected

## From the shell: `wf buoy`

`wf buoy devices | doctor | tools | call <tool> '<json>'` starts the pinned MCP server (the version in `.agents/config/mcps.json`) from `frontend/mla-tamagui`, calls one tool and prints one JSON line. It needs no MCP session and no reconnect, so use it first; `wf buoy --help` has the rest. It talks to the same Desktop broker, so the two halves below still apply.

Buoy has two halves that each need to be up: the **app** joins Buoy Desktop (broker `127.0.0.1:42831`), and the **MCP** (`@buoy-gg/mcp`, pinned in `.agents/config/mcps.json`) talks to the Desktop. `list_devices` is empty until both are. Start with `buoy_doctor`: its "Apps" line is the app half, "Account admitted" the MCP half.

## The app half: the license key

The app activates itself from `EXPO_PUBLIC_BUOY_KEY` (`features/shell/src/ui/BuoyPreviewTools.tsx`). A build without it shows a **"BUOY · Sign in"** pill and never joins Buoy: that pill means the key was not baked in, not that anybody must sign in.

- Store the key once on this Mac: `printf '%s' "<key>" | wf secret set BUOY_LICENSE_KEY` (macOS keychain; registry entry `BUOY_LICENSE_KEY`). Never put it in a file, a commit or a chat.
- `wf ship eas` (`frontend/mla-tamagui/scripts/publish-eas-update.cts`) embeds it on **any** preview branch whose appEnv is development or staging, looking in `BUOY_LICENSE_KEY`, then the Bitwarden vault, then the keychain. A production publish never gets it. It used to embed it only on the branch named `dev`, so a feature-branch update had no key (4 Dec 2026).
- Check the publish summary: `env` must list `EXPO_PUBLIC_BUOY_KEY`. It lists only variables with a value, so a missing name is the answer. The publisher also warns "no BUOY_LICENSE_KEY in the environment, the vault or the keychain".
- CI's vault token cannot read the license: CI previews ship without it by design.

## Reaching the Desktop

The app syncs to `http://localhost:42831`.

- **iOS Simulator:** nothing to do, localhost is the Mac.
- **Android emulator:** localhost is the emulator, so run `wf android adb reverse tcp:42831 tcp:42831` once per emulator boot. Without it the app has the key and still never appears.
- The Desktop log (`~/Library/Logs/Buoy/main.log`) shows `New connection ... mla-tamagui (...)` when the app joins. That line is the proof the app half works.

## The MCP half: quit Buoy Desktop (verified 5 Dec 2026)

With Buoy Desktop running, `list_devices` stayed empty and `buoy_doctor` said "No signed-in Buoy account was admitted", although the license key was valid (Pro) and the app was on the Desktop's device list. The MCP joins a running broker "as a dashboard" and the Desktop's own sign-in then decides admission. **Quit Buoy Desktop**: the MCP finds no broker on `127.0.0.1:42831`, starts its own, admits the account from `EXPO_PUBLIC_BUOY_KEY` in `frontend/mla-tamagui/.env.local`, and the app connects to that broker. Then `wf buoy devices` lists the app (`isConnected`, `tier: pro`, `access: ready`) and `wf buoy call get_console '{"pattern":"editor.highlight"}'` returns the app's console lines.

- The broker the MCP starts lives as long as that one command: the app reconnects to it on each call (the default `--wait-ms 6000` covers that). For a long recording or flow, make it one `wf buoy call` (`run_flow`, `screen_recording` with steps) and raise `--timeout-ms`.
- An MCP session that was connected to the Desktop's broker stays stuck on it after the Desktop quits; `wf buoy` does not, which is why it is the first thing to try.
- What was tried before and did nothing: keys under `BUOY_LICENSE_KEY` or `EXPO_PUBLIC_BUOY_KEY` in a repo-root `.env.local` (the MCP's project folder must be the app's, which `wf buoy` sets), reconnecting the MCP, `buoy login`.
- Still unknown: what the Desktop offers beyond hosting the broker (its UI, phone pairing).

The key for `.env.local` comes from the keychain: `printf 'EXPO_PUBLIC_BUOY_KEY=%s\n' "$(wf secret get BUOY_LICENSE_KEY)" > frontend/mla-tamagui/.env.local` (the secret guard allows a redirect into a gitignored `.env*` file and nothing else, `libraries/hook-runtime/src/guards/block-secret-exposure.mjs`).

## Habits that cost time

- The first `wf android test ... --cold-start` after a publish often ends on the Android home screen: run it again.
- The MCP is pinned to 7.0.107; Desktop 2.0.91 accepts it, a newer Desktop may not.
- `screen_recording`, `native_tap` and `sim_farm_*` need a simulator the farm owns; a simulator made by `wf test prepare-ios --fresh` is driven with `wf ios` instead, and its accessibility tree is empty (match by point, screenshot to check).

What Buoy measures for the editor: [codemirror-performance.md](codemirror-performance.md).
