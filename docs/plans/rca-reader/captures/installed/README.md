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

The [Swift behavior checks](../../../../../clis/cmla/Tests/CaptureTests.swift) cover mode isolation, target resolution, overlapping reads, one source per press, destination encoding, unavailable inputs, deadline expiry and transport validation. The granted Accessibility path still needs an installed trial.

## Failure, recovery and focus

[Installed client revision](https://github.com/nuesslerm/mobile-learning-app/commit/952ecf3fb8c4af45dac4533b7e2467cdac6cd561) · [Host times, press IDs, API state, recording digests and published run IDs](resilience.json)

CMLA used the same signature, server and permissions as the first trial. The browser stayed at MacBook size. Each desktop recording is scoped to the original window. Use the paired Reader movie and service observations to distinguish a dropped attempt from a successful delivery. The host clock records the exact key injection and observation times. The independent encoders can start on different frames.

| Source and mode | Desktop | Landscape web Reader | Observation |
| --- | --- | --- | --- |
| Chrome batches · hybrid New problem | [Outage](outage-desktop.mp4) | [Reader](outage-reader.mp4) | Stopped only the dedicated RCA deployment. One submission failed with connection refused. Restarted RCA and CMLA. Keychain pairing survived. The failed press stayed absent through subsequent captures. |
| Chrome batches · screenshot then hybrid New problem | [Rapid](rapid-desktop.mp4) | [Reader](rapid-reader.mp4) | Pressed 389 ms apart. The first call used only the image. It returned at 12.24 s, after the second returned at 129 ms. The first revised its original question. The second started a separate problem and stayed selected. The new base answer completed. The older revision failed generation. |
| Chrome batches → Firefox · configured hybrid | [Switch](switch-desktop.mp4) | [Reader](switch-reader.mp4) | Switched to the controlled Firefox window after image acquisition started. CMLA rejected the changed target at 57 ms. No submission. The original Chrome recording continues showing Chrome by design. |
| Chrome editor control · hybrid New problem | [Editing](editing-desktop.mp4) | [Reader](editing-reader.mp4) | Focus stayed on the editor. No blur. Scroll stayed at 441.5. The selected range 158–160 survived the shortcut. Typing `<` replaced `<=` and moved the caret to 159. The front process, window, cursor and clipboard change count stayed the same. |
| Firefox batches · screenshot New problem | [Firefox](firefox-desktop.mp4) | [Reader](firefox-reader.mp4) | Selected screenshot in setup and pressed New problem on Firefox. No AX read ran. The only receipt arrived at 144 ms. RCA returned the 867,015-byte 3024 × 1900 window. The answer streamed 2,493 characters and timed out. |

The outage trial initially compared the global event sequence. The counter fell from 154 to 153 after service restart. RCA saves the library before incrementing the notification counter. Comparing all 29 saved answers, the selected ID and every source before and after the restart showed identical state. Further snapshots after the next two presses also excluded the failed ID. Keep the counter discontinuity visible for reconnect testing.

The [editor control](editing.html) is a local interaction test. It is outside the ranked corpus. Open it in Chrome at 1512 × 950 without changing the selection. Capture, then type `<`. The output under the editor shows the result. An initial keyboard driver returned before the character was visible. The recorded trial used a normal System Events keystroke and waited for the document to report that the edit landed. Only the test driver types or switches windows.

## AX selection and visible text

An isolated Swift test supplied accessibility values directly. Four checks failed before the change. The document's own selection was lost. Unavailable and stale ranges returned the entire editor. Starting inside a surrogate pair produced a partial character. Full-document capture now keeps selected text, indentation and repeated lines. In visible mode, the collector rejects invalid boundaries, unbounded editor values and selections it cannot place in visible text. Both signed builds verified and all ten [Swift behavior groups](../../../../../clis/cmla/Tests/CaptureTests.swift) passed.

[Chrome batches desktop](ax-denied-desktop.mp4) · [landscape web Reader](ax-denied-reader.mp4) · published run `run-d42d071d03eb4d8e`

After installing that build, the actual AX-only shortcut still had no Accessibility grant. The Reader harness started at 1798697447701 ms UTC, with the desktop recording ready 762 ms later. Press `D46D149D-A250-4421-A04F-82883D8F4D37` began at 1798697448582 ms. It ended empty after 27 ms with zero text blocks, no image read and no submission. The 44-answer state, selection and event sequence 242 were byte-identical across the press. This exercises the permission guard only. Granted document reads and successful paired captures still require macOS consent.

## Granted AX and simultaneous window capture

After macOS consent, the signed build at `9592110cf` used Chrome's live TypeScript Playground with the [batches task](../problems/batches.ts). Select each mode in setup and press ⌃⌥⌘N once per mode without changing the document. The source window measured 1512 × 950 points on the built-in display. The landscape web Reader and the desktop sender were paired to the same private Mac deployment. [Measurements, capture IDs and recording offsets](granted.json) use elapsed microseconds starting at the installed shortcut handler.

| Mode | Recordings | Time to receipt | Published harness run |
| --- | --- | ---: | --- |
| AX | [Chrome](ax-desktop.mp4) · [Reader](ax-reader.mp4) | 89.7 ms | `run-6e23cd3098217fb0` |
| Hybrid | [Chrome](hybrid-desktop.mp4) · [Reader](hybrid-reader.mp4) | 228.3 ms | `run-d0bd19e9283cf405` |

Both saved sources returned the same [345 AX blocks](batches-ax.json). AX only made no image request. In hybrid the reads started 7 μs apart and ended at 61.7 ms and 193.3 ms. One submission preserved the text together with the [3024 × 1900 window](batches.png). Each press opened its own problem. The earlier denied run above covers partial delivery.

Both base answers completed and appeared in Reader. Both returned Python for a request to add TypeScript tests. The two higher levels generated for hybrid failed. Count both base answers as incorrect in quality analysis.
