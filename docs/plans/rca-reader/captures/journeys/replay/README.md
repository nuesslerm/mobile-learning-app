# Reader replay dashboard

[Open the redacted examples](https://nuesslerm.github.io/mobile-learning-app/reader-replays/rca.html) · [Watch the controls](dashboard.mp4) · [Run the same browser test](dashboard.lua)

Use the selector to switch between recordings. Scroll over the video, filmstrip or waterfall to scrub. Drag the filmstrip to pull a frame under the orange line. A row or metric jumps to its event. Zoom keeps the current frame in view. Play runs all three views on the same clock. The arrow keys step by 100 ms and Shift changes that to one second.

**Recording test · pass** means the interaction ran. Score the generated code separately. The [iPhone and web runs](../cues/README.md) represent a two-press hybrid journey and a history restoration. The simulator frame sample follows settlement. The first delta means RCA streamed output. Neither is an exact measure of the first frame painted. Parallel model attempts overlap and must not be added together.

## Publish a recorded run

Run `wf test publish "$RUN" --out "$OUT"` or use the harness publisher. For recorded scripts named with a reader, rca or cmla path component, the normal report and a synchronized replay ship together. Other scripts opt in by including `rca.json`. The output JSON and bundle give the relative replay path. Open `$OUT/rca.html` for the index or `$OUT/<runId>/rca.html` for a single run. Keep the adjacent video. A directory can also be served over HTTP with range support. No dependency or remote script is required.

The [trace](../cues/iphone/rca.json) is a small allowlist of timing measurements to write next to [report.json](../cues/iphone/report.json) before publication. Every time is an integer in milliseconds relative to the harness's startedMs. The optional originMs places zero at the first submission. The optional videoStartMs maps the first frame to that clock. Without it the publisher uses the recorded start call or labels the estimate. A span has a name, kind, startMs and endMs, plus optional detail and failed. Equal times mark an instant. Use capture for the sender, model for provider attempts, token for the first nonempty text received from one call, stream or delta for RCA, reader or paint for observation, and settle for terminal state. Harness calls come directly from the report. Missing measurements appear as dashes. A run without a trace still has the device waterfall.

Keep source text, credentials, private URLs and raw service logs out of the sidecar. A replay inherits the recording's visibility. Only the two reviewed excerpts in this folder's sibling cues directory are published to the public site. Never point the site generator at an unreviewed output directory.

## Reading a model call

Select a row for the press, approach, attempt and timing. In the iPhone example the first text at 6.268 s belongs to L1. The milestone at 24.346 s belongs to L3. A chunk can contain many tokens. The Reader frame after settlement is an upper bound on when content appeared. The 29.81 s wait overlaps inference while the test waits for all approaches.

Keep each model followed by its text and section spans in the sidecar, with the same model name in their detail. The chart preserves these relationships before sorting events by time. To describe waits, include a `waits` array of name and detail in the order of the report's extended waits. A missing predicate stays unknown.

For a controlled local debug run on Unix, set `RCA_PRIVATE_REPLAY_DIR` to an absolute, owner-only directory outside the input recording folder. Use a private, loopback-only server with that directory at `/requests`. Each request gets a UUID file. Include only its `request_id` as `requestId` on the model span. **View prompt & context** loads the body on demand, including any images RCA supplied to the executor. Provider-internal additions are outside this trace. Release builds never write these files. Avoid serving this directory on a shared machine and remove it when finished. Do not copy it into a publication or upload an unreviewed recording.

The updated browser check took 6.0 s at 1464 × 964 and verified the wait and L3 marker in addition to scrubbing and playback (`run-35a08519f85c4509`). A local-only browser check opened a newly recorded Flight request and found the actual tutor instructions and task context in 1.7 s (`run-256b1e235be7f0cd`).

## Reproduce the site

From the repository root, set OUT to an empty directory and run the following.

```sh
for target in web iphone; do
  wf test publish "docs/plans/rca-reader/captures/journeys/cues/$target" --out "$OUT" --no-record
done
```

The original headless harness run took 4.8 s at 1464 × 964. Its published ID is `run-bedc71ee4f2ea19d`. The first test incorrectly assumed that a swipe to the left produced a negative wheel event. The desktop device scrolls forward in that case. The test now checks the amount moved and the exact positions of the two event jumps. The iOS simulator stores a portrait video of the landscape window. Both the filmstrip and the player use the screen dimensions to rotate it.
