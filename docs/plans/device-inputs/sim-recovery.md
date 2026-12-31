# Recovery on the simulator

[Tested revision](https://github.com/nuesslerm/mobile-learning-app/commit/9a7bc857436f483c1a23c803c3d3399136782781) · [Recording](sim-recovery.mp4) · [Receipts and transport events](sim-recovery.json)

The landscape iPhone 14 Pro simulator used the [same lab and real RCA setup](sim-inputs.md) on December 30 UTC. Recorded excerpts run at up to 1.65× with selected frames held for reading. The report omits connection inputs, including their digests. The first receipt identifies the prior camera source.

## User-visible outcomes

[Failure scenario](sim-faults.lua) starts from a saved palindrome solution. It uses ordinary capture controls and waits for specific fixture events. Pass a separate directory for screenshots as `out`. Both scenarios read the [recorded inputs](inputs/) from the repository root or the directory specified by `inputs`. The default iOS sample contains the nine ASCII bytes `not-a-png`. Use `--env invalid="$PWD/docs/plans/device-inputs/inputs/recovery/invalid-web.png"` to replay the browser sample. An earlier exploratory run wrote a screenshot over its own invalid input. The changed digest identified the mistake. The recorded test uses distinct locations.

| Action | Result |
|---|---|
| Audio with no input, then denied permission | Missing input and permission messages. No device recording. |
| Unavailable camera, cancelled picker, empty clipboard, malformed image, empty audio | The previous solution remained on screen. Each attempt stayed in the capture sheet and only the selected source advanced. The empty audio case uses the explicit empty-input fault. The malformed image uses real invalid bytes. |
| First recording cancelled | The occurrence was consumed once and ended cancelled after 4,471 ms. No transcript for that recording. |
| Second recording with a requested 1,500 ms delay | The runner waited for consumption and playback completion. After 3,462 ms it could stop safely. Whisper returned “Why do we need two pointers?” and one answer was saved on the palindrome path. |

## Lost upload and receipt

[Replay scenario](sim-replay.lua) started after pairing the app through a disposable loopback WebSocket relay. The relay forwarded authentication and traffic to the same RCA instance. It supplied no transcript or answer. It broke the client connection on the first `speech.transcribe` request before forwarding it. The reconnect sent identical audio bytes, matching the only microphone receipt. The relay forwarded the real transcript, then cut the connection after RCA accepted `problem.capture` and before its receipt reached the app.

On the next connection, the app resubmitted the same capture ID with the same payload digest. RCA returned the same answer ID. There was one speech source and one completed generation. After a cold relaunch with a fresh device invitation the Sources panel displayed that transcript. Two independent `problem.get` reads before and after reopening matched the saved text. No fixture remained pending.

The [queue tests](../../../frontend/mla-tamagui/features/reader/data/__tests__/captureQueue.test.ts) exercise a separate race deterministically. They hold the audio file move, queue a later image for a different parent and reopen the feed before releasing the move. They verify the audio is delivered first, both parent IDs survive, and replay uses the saved transcript. This is a unit test with controlled storage and socket responses. It simulates a feed reopening during the save, without claiming survival of an OS kill before the first durable write.

`wf test publish` bundled all three simulator runs. The iOS metrics request returned HTTP 400. The report includes the local run IDs and the verified observations.
