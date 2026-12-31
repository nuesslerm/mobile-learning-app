# C2 · Installed CMLA

## Chrome · TypeScript Playground · batches · partial hybrid

[Pairing recording](pair.mp4) · [desktop recording](chrome-batches-denied-desktop.mp4) · [landscape web Reader recording](chrome-batches-denied-reader.mp4) · [measurements and recording digests](denied.json)

The Apple Development signed CMLA 0.2.0 build ran from Applications. A one-use code paired it to the private Mac OrbStack deployment. Relaunch restored the Keychain device. The installed client used loopback on that host. Web Reader used HTTPS to the same deployment. The result file identifies both the service and executor commits. No recording contains a usable pairing credential.

The controlled Chrome window showed the [batches exercise](../native/chrome/batches/1.png) on the live TypeScript Playground. Its window measured 1512 × 950 logical points on the built-in MacBook display. The harness started recording Reader 634 ms before the desktop recording reported ready. To align the two recordings, use the press times and the host timestamps in the result file. These are harness timestamps and can differ from encoded video presentation times.

| Shortcut | Observed behavior with Screen Recording granted and Accessibility denied |
| --- | --- |
| ⌃⌥⌘A | Only AX ran. It returned zero blocks. CMLA dropped the attempt after 24 ms with no image read or upload. |
| ⌃⌥⌘N | New problem with hybrid explicitly selected. AX started at 4.8 ms and the image at 5.0 ms. AX failed at 6.0 ms. The full window finished at 190 ms. One submission received a receipt at 207 ms. |

The two press timestamps were 158 ms apart. RCA returned one image source with the original hybrid request metadata. Downloading that source from RCA produced a 3024 × 1900 PNG of the intended window. The base answer identified the requested TypeScript tests and completed. Both higher levels failed. This checks delivery and the primary answer reaching Reader. Correctness and level selection still require the benchmark.

## Findings retained

- The first shortcut harness process exited before macOS delivered the event. Waiting for the registered handler's acknowledgement fixed that measurement defect.
- The first recorded hybrid attempt returned a 132 × 40 thumbnail. A second diagnostic logged a 66 × 20 sharing label under Chrome's PID ahead of the browser. The app now recognizes this contained label. The corrected run above recovered the full window while the OS indicator remained active.
- Two full Firefox breaker replays with the revised executor reached RCA. The cold run hit the 30 s deadline. The second view streamed partial code before the same deadline. Count both as generation failures. The previous request-size rejection occurred earlier in the pipeline.

The [Swift behavior checks](../../../../../clis/cmla/Tests/CaptureTests.swift) cover mode isolation, target resolution, overlapping reads, one source per press, destination encoding, unavailable inputs, deadline expiry and transport validation. Real granted AX, target change, rapid submissions, failure recovery and preservation of editing state require separate installed observations.
