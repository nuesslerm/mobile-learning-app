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

Open the CMLA menu or reopen the running app in Finder. Choose **Pair with RCA…** and enter the RCA HTTPS origin and a single-use code from `wf rca pair --service`. Local testing also accepts HTTP on loopback. CMLA stores the issued device token and its endpoint together in the login Keychain. Forgetting the server removes this local credential.

Grant Accessibility for document text and Screen Recording for window images in System Settings. Each permission is independent. Choose a browser mode explicitly during the comparison. The menu lets you record or reset each shortcut separately.

| Default keys | Action |
| --- | --- |
| ⌃⌥⌘S | Capture with the selected browser mode |
| ⌃⌥⌘D | Window image only |
| ⌃⌥⌘A | Accessibility text only |
| ⌃⌥⌘N | Start a new problem with the selected mode |

Chrome and Firefox support all three modes. In other apps the configured shortcut takes an image. Explicit text capture uses the focused window. An unpaired installation sends nothing. The configured browser shortcut requires a mode selection.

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
