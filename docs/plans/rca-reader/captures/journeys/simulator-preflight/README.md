# Landscape iPhone recovery check

[Regular chat recording](chat.mp4) · [Capture identity, answer digests and four harness reports](results.json) · [Original Chrome session](../../expanded/recordings/chrome-page.mp4) · [Original web Reader](../../expanded/reader/t-chrome-page-hybrid-1.mp4)

The fresh iPhone 17 simulator restored a hybrid pagination answer from the [hosted comparison](../../expanded/results.md). It grouped the window image and 292 accessibility blocks under one capture. Regular chat showed the same answer. The saved exchange contained an 8,025-character source message and a 4,507-character response. The response matched across the original comparison, Reader state, thread history, mobile chat projection and Reader after relaunch.

The pairing and recovery checks passed. The earlier **answer still fails the task** because it supplies Python for a TypeScript fix. This check reused an existing discussion. It contributes no new shortcut or inference trial to the installed journeys.

## Reproduce

1. Select the saved pagination discussion in the test service, or use an equivalent completed hybrid submission. Keep the RCA service and its regular chat adapter on the same project. Record the selected ID, thread, sources and answer digest.
2. Use `wf test prepare-ios --fresh mla-reader-143 --expo-go` and the [device lab setup](../../../../device-inputs/sim-inputs.md) with a private input session. This run used iOS 27, Expo Go 58.0.7, a local Metro build and Appium with its headless simulator option. Open the Reader in landscape. Pair using a fresh RCA invitation delivered through the private clipboard fixture.
3. Inspect Sources, then open the answer in chat from Follow-up. Pair the desktop with its own single-use invitation. Check the visible task and scroll the answer. Relaunch the Reader. Compare the selected IDs and source list before and after. Compare both messages from `thread.history` with the bounded mobile chat projection. Require the same thread, a settled assistant message and identical text. Compare its UTF-8 digest to the original sample.
4. Publish each `wf ios test` report with `wf test publish`. Only the chat recording is included here, reduced to landscape 1310-pixel width. The original source and web clips are from B4 and were recorded earlier.

The first setup attempt requested a previously used simulator that was unavailable. A new named simulator fixed the missing source. The initial idb inspection returned an empty accessibility tree before launch. The four recorded stages used the Appium driver.
