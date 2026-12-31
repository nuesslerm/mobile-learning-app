# B2 · Screenshot replay on December 31

**Seven of 12 first views produced an answer. None of the 12 second views produced a revision.** The desktop sender got online receipts for every image. Every original could be read back intact. The first loss occurred between RCA and the inference executor.

[Per-step results and run IDs](results.json) · [Native originals](../native/README.md) · [Case rubrics and examples](../pilot.json) · [Evidence checks](replay.test.mts)

## What the learner saw

Times below are seconds after starting the desktop sender. A dash means no qualifying result. The first two columns measure the initial view. All follow-ups failed in 1.06–1.42 seconds. Firefox produced no output on five of the six initial views.

| Source and case | First useful guidance | First correct approach | Full code streamed | What survived in chat |
| --- | ---: | ---: | ---: | --- |
| Chrome · oranges | 24.97 | 25.16 | 26.10 | Multi-source BFS. Five grid checks passed. The Python answer did not fill the C++ editor stub. |
| Chrome · flight | 11.68 | 11.68 | 13.19 | Two-state Dijkstra with integer discount. Four price checks passed. |
| Firefox · flight | 12.33 | 12.33 | 13.77 | Independent two-state solution. Four price checks passed. |
| Chrome · workers | 13.50 | — | 13.63 | Identified the module configuration and showed the constructor. The answer assumed the job was to make a Python dictionary. |
| Chrome · breaker | 24.22 | — | 25.66 | Described the timeout threshold and probe, then implemented a Python class instead of the TypeScript method. |
| Chrome · expiry | 22.21 | — | 22.95 | Correct diagnosis of the boundary, deletion and zero. The patch was Python with an undefined `number` annotation. |
| Chrome · batches | 14.17 | — | 14.47 | Identified when validation occurs. Reimplemented the generator and omitted the requested tests. |
| Firefox · all except flight | — | — | — | No saved answer. |

The initial algorithm checks passed on three of 12 openings. No sequence reached a verified final solution. We counted a specific useful observation separately from a solution. The two-state and simultaneous-source landmarks count as correct approaches only because the implementations passed the checks. The cost and walkthrough were reviewed alongside them. The 13 results in the JSON came from the first Python code block after the answer, run unmodified in a networkless, read-only container with Python 3.11.2, a non-root user and a memory limit. The grid driver calls the function with each manifest grid. The flight driver supplies standard input. These examples do not establish contest time limits.

The two views shared a thread and question in all 12 cases. Every second receipt pointed back to the first and retained both images. Seven failed updates still showed old code with a retry message. The other five had no code. For Firefox workers the last sample still said Reading and the repeat showed Retry. Reopening the public transcript and T3 chat projection returned exactly the first assistant text in the seven successful threads. For the other five the transcript was empty and T3 returned thread not found. The ordinary mobile chat also displayed the saved Firefox flight answer after pairing. No second answer appeared.

Each of 12 identical resubmissions returned the previous receipt in 99–159 ms with unchanged source count, generation and saved text, and zero problem events. The Chrome breaker repeat was on the fresh replay below. Resending the same screenshot did not recover a failed answer.

## Recordings

Each recording shows the screenshot mode on a landscape web Reader. The source browser names identify the original window. The image links in the native report identify the matching input. Videos and bundles for third-party material stay local.

| Source | First view | Follow-up | Repeat |
| --- | --- | --- | --- |
| Chrome · batches | [Answer](chrome-batches-1.mp4) | [Stale code](chrome-batches-2.mp4) | [Repeat](chrome-batches-2-repeat.mp4) |
| Chrome · expiry | [Diagnosis](chrome-expiry-1.mp4) | [Stale code](chrome-expiry-2.mp4) | [Repeat](chrome-expiry-2-repeat.mp4) |
| Firefox · expiry | [Failure](firefox-expiry-1.mp4) | [Failure](firefox-expiry-2.mp4) | [Repeat](firefox-expiry-2-repeat.mp4) |
| Chrome · breaker | [Answer](chrome-breaker-1.mp4) | [Stale code](chrome-breaker-2.mp4) | See fresh run |
| Chrome · breaker fresh | [Timeout](chrome-breaker-1-fresh.mp4) | [Failure](chrome-breaker-2-fresh.mp4) | [Repeat](chrome-breaker-2-fresh-repeat.mp4) |

## Failure boundary

We constructed a minimal POST to `/session/probe/prompt_async` with each original PNG in an inline data URL and both PNGs in order for the revision. The published `exec-proc` 0.1.1 HTTP parser accepted all 24 JSON requests. Its session sender rejected 17 with InvalidArgs at the 1,048,576 byte line limit. The sizes are lower bounds before adding the prompt. Seven opening requests measured 624,478–1,025,730 bytes, five measured 1,113,190–1,200,270 bytes and the pairs measured 1,205,100–2,421,256 bytes. This reproduces the exact failure split. The model attempts for the oversized cases never reached acceptance. The host stops the session when sending the request fails, which explains the generic session-ended error.

Two separate timeouts are excluded from that split. The initial M3-only configuration reached the 30 second deadline. The measured matrix used MiniMax M3.1 Flash with M3 backup as in the earlier device journey. A fresh problem created from the committed Chrome breaker PNGs under those same settings reached inference for the first image but timed out after 30 seconds. The second image again exceeded the limit. The original and fresh threads have distinct IDs and matching input hashes.

## Reproduce

Use the [tested revision](https://github.com/nuesslerm/mobile-learning-app/commit/f31bdd6a0d5833408fc33f3c4007604008116e10) with a paired local RCA, an isolated executor and a fresh web export. The executor image digest was `sha256:961431db684f56d6c47400415275f8f45b80a9c02aa380b9e7938107044d718e`. Open the web Reader in an iPhone 15 Pro landscape browser harness, pair Reader to the same service and subscribe to `problem.subscribe`. Set RCA_BEARER to the paired desktop bearer in the environment. Use the actual private socket URL and a new queue directory.

```sh
case_dir=docs/plans/rca-reader/captures/native/chrome/breaker
wf rca capture --url "$RCA_SOCKET" --directory "$QUEUE" --new "$case_dir/1.png"
# Wait for problem.get to have no working levels, then inspect Reader and thread.transcript.
wf rca capture --url "$RCA_SOCKET" --directory "$QUEUE" "$case_dir/2.png"
# After settlement, send the same image again.
wf rca capture --url "$RCA_SOCKET" --directory "$QUEUE" "$case_dir/2.png"
```

Record receipts, original bytes from `problem.source`, ordered deltas, the first complete base answer and final level settlement separately. Observe changes in Reader status, explanation and code through the browser harness at 125 ms intervals. Reader times are first observed text in the rendered component, which can include content below the fold. They are upper bounds for those text changes. A heading, a problem restatement and stale code do not qualify. `fullCodeStreamMs` measures delivery of the eventual full code block on the public stream. A null means the event was absent or the criterion was unmet. Compare the saved assistant text and reopened chat with the original base answer, byte for byte.

All 41 harness runs went through `wf test publish`, including pairing, the configuration trial, 38 measured submissions and the ordinary chat check. Harness success means that observation worked. Answer outcomes are scored independently. Use `node --test docs/plans/rca-reader/captures/replay/replay.test.mts` to check the published evidence. The 25 prior source checks and three replay checks passed with the native archive available.

This is a local service replay. The [installed B1 shortcut](../native/installed-chrome-batches.mp4) still failed in Vision before delivery. No installed capture, simulator, hosted inference or production default is certified by this replay.
