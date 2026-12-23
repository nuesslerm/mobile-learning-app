# CMLA

CMLA is the macOS capture agent: a background menu-bar app that captures the main display on a customizable global shortcut, runs local Apple Vision OCR, and optionally adds the frontmost app's Accessibility (AX) text. It never writes the screenshot to disk.

## Build and install

```sh
export CMLA_SIGN_ID="Apple Development: <your identity>"   # keeps TCC grants across rebuilds
clis/cmla/build.sh
cp -R clis/cmla/dist/CMLA.app /Applications/CMLA.app
open -a /Applications/CMLA.app
```

`CMLA.app` is an `LSUIElement` app: it has no Dock icon or main window and runs only in the menu bar. Closing its settings/recorder windows keeps the process running in the background; only **Quit CMLA** stops it. Grant **Screen Recording** when prompted (menu: Grant Screen Recording…); optional **Accessibility** is needed only when **Include Frontmost App Text (AX)** is enabled.

## Menu

- **Capture Now** — runs the same action as the global shortcut (default `⌃⌥⌘S`).
- **Shortcut ▸ Record Shortcut…** — press the desired key combination; requires `⌃`, `⌥`, `⌘` or a function key. Saved in `UserDefaults` and registered with Carbon `RegisterEventHotKey`.
- **Include Frontmost App Text (AX)** — off by default; adds the frontmost app's accessibility tree text.
- **Ingest Server…** — optional `POST` endpoint and device bearer (token in Keychain). With no endpoint set, captures are copied to the clipboard.
- **Start at Login** — registers the app with `SMAppService.mainApp`.

Diagnostics are appended to `~/Library/Logs/CMLA.log` (timings and error messages only; no screen text).
