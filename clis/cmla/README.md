# CMLA

CMLA sends a Mac window capture to the paired RCA service on each global shortcut. Captured material can include text outside the viewport. Use only material you are allowed to send.

## Setup

Build with a stable signing identity so macOS can recognize the app across rebuilds. Quit any existing CMLA instance before replacing it.

```sh
export CMLA_SIGN_ID="Apple Development: <your identity>"
clis/cmla/build.sh
ditto clis/cmla/dist/CMLA.app /Applications/CMLA.app
open /Applications/CMLA.app
```

Open the CMLA menu or reopen the running app in Finder. Choose **Pair with RCA…** and enter the RCA HTTPS origin and the shared Reader password. Private servers also accept a single-use code from `wf rca pair --service`. Local testing also accepts HTTP on loopback. CMLA stores the issued device token and its endpoint together in the login Keychain. Forgetting the server removes this local credential.

Grant Accessibility for document text and Screen Recording for window images in System Settings. Each permission is independent. Capture and New problem default to **Text and screenshot** in supported browsers. CMLA remembers any mode you select in the menu. The menu also lets you record or reset each shortcut separately.

| Default keys | Action |
| --- | --- |
| ⌃⌥⌘S | Capture with the selected browser mode |
| ⌃⌥⌘D | Window image only |
| ⌃⌥⌘A | Accessibility text only |
| ⌃⌥⌘N | Start a new problem with the selected mode |

Chrome and Firefox support all three modes. In other apps Capture and New problem take an image. The text-only and screenshot-only shortcuts override the selection for one press. An unpaired installation sends nothing.

To provision the Mac before launching CMLA, pipe the password directly to the signed application. It verifies the destination before replacing the Keychain entry. Relaunch CMLA to load a changed pairing.

```sh
wf secret get RCA_READER_PASSWORD | /Applications/CMLA.app/Contents/MacOS/CMLA --pair-stdin "$READER_ORIGIN"
```

Choose **Hide from Menu Bar** to keep the keyboard shortcuts active without the menu item. Open CMLA again from Applications or Spotlight to restore it. **Quit CMLA** stops the shortcuts. Capture still requires an explicit shortcut and macOS permissions.

## Portable Mac build

Set `RCA_READER_PORT` on the Mac RCA service to enable a separate loopback listener. Set `RCA_READER_ORIGIN` to the exact public HTTPS origin with no trailing slash. Forward only that listener. Keep the general RCA port private. The public socket accepts Reader captures, selection, reads, subscriptions and retries. Workspace commands and deleting problems are excluded.

With the same origin and local port exported in the build shell and `CMLA_SIGN_ID` set, run the following command.

```sh
clis/cmla/build.sh --paired
```

The build requests a package credential over loopback using `wf secret get RCA_READER_PASSWORD`. The resulting universal `dist/CMLA.zip` runs on Apple silicon and Intel Macs with macOS 14 or newer. Keep the ZIP private. Each copy can enroll a device with access to the same Reader history. The shared BWS password stays on the build Mac. Only use a trusted destination Mac. A development signature is for testing and does not provide Developer ID notarization.

Unzip, move CMLA to Applications and open it. First launch automatically verifies the connection and saves a device token in Keychain. An existing pairing takes precedence. Choose **Re-pair with RCA** to request a fresh token from the bundled address. **Forget** pauses automatic pairing. Re-pair resumes it. A failed re-pair preserves the last working token. Grant Accessibility and Screen Recording on each Mac for hybrid capture. A normal build omits the package credential.

## Capture

Each press starts a destination lookup and the requested reads. New problem skips the lookup. Hybrid returns as soon as both inputs resolve. The provisional deadline is one second from the press. A missing input can yield a partial hybrid capture. A missing window, lost target, failed lookup or two unusable inputs drop the attempt. CMLA sends once, with no disk queue or automatic retry. A later press can proceed immediately. The separate `wf rca capture` sender retains its queue.

Read-only accessibility depends on what the app exposes. Editors and canvas content can be incomplete. macOS controls all permission prompts and recording indicators. Capture does no local OCR and leaves the clipboard alone.

## Verification

Run the following on macOS from the repository root.

```sh
mkdir -p clis/cmla/dist
swiftc -swift-version 5 -parse-as-library \
  clis/cmla/Sources/CMLA/{Press,CaptureEngine,AXTextExtractor,Log,IngestClient}.swift \
  clis/cmla/Tests/CaptureTests.swift -o clis/cmla/dist/check
clis/cmla/dist/check
```

A development build (`CMLA_DEBUG=1`) records timing, dimensions and failure metadata in `~/Library/Logs/CMLA.log`. Development launch arguments `-benchmarkDeadline 200` and `-benchmarkVisible YES` select the shorter deadline and a viewport filter. Verify actual fact equivalence before scoring a visible-only sample. The [installed run report](../../docs/plans/rca-reader/captures/installed/README.md) includes the observed limitations.

### Replay one capture without taking focus

Use a trusted checkout on macOS and an isolated RCA test service. Supply its paired device bearer in `RCA_BEARER`. Build the debug executable separately. The app can stay open and the normal build excludes this executable.

```sh
clis/cmla/build.sh --fixture
wf rca capture --cmla-fixture --url ws://127.0.0.1:8787 --new --ax first.json first.png
wf rca capture --cmla-fixture --url ws://127.0.0.1:8787 --ax second.json second.png
```

Choose the [paired inputs](../../docs/plans/rca-reader/captures/comparison/acquisition.json) by browser, case and step. Use the AX file alone for text, the PNG alone for screenshot or both for hybrid. The JSON file contains `scope` and ordered `blocks`, each with a role and text. Use the original PNG bytes. A missing or malformed supplied file fails the attempt. The test command reads no windows or Keychain entries and never queues a retry.

Each invocation makes a fresh press. The native sender uses the current RCA selection unless given `--new`. The output includes the fresh `id`, requested `mode`, timestamp, sequence and acknowledged `receipt` ID. A duplicate can return an earlier receipt. Wait for Reader and the saved thread separately before scoring the answer.

This verifies assembly, destination lookup and delivery. Keep a separate installed test for global shortcuts, focus, permission behavior and live acquisition timing.
