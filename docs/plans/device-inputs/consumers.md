# Chat, terminal, voice editing and camera video

[Recording](consumers.mp4) · [Run IDs, input receipts and hashes](consumers.json) · [Consumer stages](consumers.lua) · [Voice journey](../../../e2e/voice-edit.lua)

## Live browser integration

We ran Chromium in the iPhone 15 Pro portrait frame against the local device lab export. The application used a private fixture session, separate RCA and T3 pairing, a local RCA service and an isolated executor. Whisper.cpp transcribed the audio. The live planner proposed the edit. The fixtures supplied media and clipboard input only. These checks cover app behavior with supplied data. They cannot establish hardware quality, native permissions or phone performance.

| Action | Observed result |
| --- | --- |
| Open a generated MP4 | The device lab consumed one video. The browser decoded the two-second clip and reported `Played 1280 × 240` on playback end. The receipt alone only proves file delivery. |
| Dictate an edit | In Two Sum, Start consumed the [WAV](../../../e2e/voice/declare-an-empty-dictionary-called-visited.wav). Send followed the completion event. The transcript was “Declare an empty dictionary called \"visited.\"” and the planner applied `visited = {}` with zero warnings. |
| Reopen the conversation | Reader recovered the saved solution. Discuss in Chat opened the ordinary chat client. Paste code instead redeemed a separate invitation. The Two Sum conversation appeared in the workspace. |
| Attach and dictate in a live terminal | The executor received a JPEG with exactly the supplied SHA-256. A fresh occurrence of the same WAV went through terminal transcription. The spoken instruction appeared in the terminal input. No command was submitted. |
| Paste twice | An empty queue showed “Missing device input for clipboard.” The next paste inserted the supplied note and cleared the diagnostic. No physical clipboard data appeared. |

We first verified the consumers with the old browser override still installed. We removed it, rebuilt the harness, restarted the browser and repeated all five stages in a new session. Every replay used the same file hashes and different occurrence IDs. No media remained queued. The recording combines the pre-removal and first post-removal runs with waits shortened and stills held for reading. The second run starts around 37 seconds. We omitted connection details and private pairing receipts.

## Repeat the checks

1. Use the [voice setup](../../runbooks/device-lab-voice-edit.md) with both device lab flags, the voice editing flag and a real RCA service. Start a fresh fixture session. Use a disposable terminal workspace and a saved Two Sum problem from the [web journey](web-journey.md). The voice planner needs an ask root within the executor checkout.
2. Start a fresh browser device with `wf browser start-device --device reader --screen-size iphone-15-pro --orientation portrait --mute-audio`. Run each consumer stage in the same tab using the command below. Supply the Reader page URL, an existing screenshot directory and the stage. Use a private service client to queue connection details so they stay out of commands and reports.
3. Run `video`, then run the separate voice journey from the voice setup with `--reuse-device --device reader --env live=1 --env problem=two-sum --env chunk=1`. Verify the reviewed transcript and applied buffer in `result.json`.
4. Queue the RCA address and a fresh invitation as two clipboard entries. Run `reader`. Queue the T3 pairing link as a third clipboard input and pass its occurrence ID as `--env chat="$id"` to `chat`.
5. Run `terminal`. From the repository root the stages use the [recorded MP4 and JPEG](inputs/consumers/) and the existing WAV. Use `image` and `wav` only to override those defaults. Compare the staged file digest inside the disposable executor with the upload. Check the inserted words and note. Publish each bundle with `wf test publish`. End the session and remove the disposable workspace.

```sh
wf browser test docs/plans/device-inputs/consumers.lua --device reader --reuse-device \
  --env APP_URL="$reader" --env out="$out" --env stage="$stage" \
  --test-output-dir "$bundles/$stage"
```

## Verification and limits

The [receipts](consumers.json) retain the initial failures. The old daemon had exited while idle, a replacement browser required fresh pairing, and one attempt overlapped an active recording. The first live edit reached transcript review but the planner rejected an ask directory outside its checkout. We corrected the test service configuration and verified a complete Two Sum edit. All five stages passed after removal. We then integrated the concurrent browser daemon refactor and ran the same five stages twice more. In the first replay the terminal echoed the pasted text after its screenshot. The hierarchy confirmed the words. The final replay waited for the visible note before taking the screenshot. All ten stages passed. `wf test publish` accepted metrics for all 28 bundles, including diagnostics.

The ordinary web export contained none of the six pairing, failure or video markers present in the enabled build. Local checks passed for the recorder, terminal, queue and build gate (11 tests), mounted voice (9), mounted chat and pairing (45), TypeScript and lint. The Rust libraries passed 96 tests. Both affected browser end-to-end cases passed with the installed Chromium path supplied to the isolated test home. Of 53 harness flow tests, 52 passed. The unrelated tunnel test requires a free port 18787. The Mac's existing RCA Local installation was listening there and the tunnel reported that the port was already forwarding. We left that service running.

Android retains its recorder file swap. The [iOS simulator](sim-journey.md), [retry checks](sim-recovery.md) and [browser comparison](web-journey.md) cover the Reader requirements for [issue 139](https://github.com/nuesslerm/mobile-learning-app/issues/139).
