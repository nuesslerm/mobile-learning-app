# B2 · Screenshot replay on December 31

Four of six retained first views completed. No second view produced a revision.

[Per-step results and run IDs](results.json) · [Native originals](../native/README.md) · [Case rubrics and examples](../pilot.json) · [Evidence checks](replay.test.mts)

## What the learner saw

Times below are seconds after starting the desktop sender. A dash means no qualifying result. The first two columns measure the initial view. All follow-ups failed in 1.06–1.42 seconds. Firefox produced no output on five of the six initial views.

| Source and case | First useful guidance | First correct approach | Full code streamed | What survived in chat |
| --- | ---: | ---: | ---: | --- |
| Chrome · oranges | 24.97 | 25.16 | 26.10 | Multi-source BFS. Five grid checks passed. The Python answer did not fill the C++ editor stub. |
| Chrome · flight | 11.68 | 11.68 | 13.19 | Two-state Dijkstra with integer discount. Four price checks passed. |
| Firefox · flight | 12.33 | 12.33 | 13.77 | Independent two-state solution. Four price checks passed. |
| Chrome · workers | 13.50 | — | 13.63 | Identified the module configuration and showed the constructor. The answer assumed the job was to make a Python dictionary. |

The combined screenshots exceeded the one MiB request limit. Each of six identical retries reused the original receipt.

## Reproduce

Use the [tested revision](https://github.com/nuesslerm/mobile-learning-app/commit/f31bdd6a0d5833408fc33f3c4007604008116e10) with a paired local RCA, an isolated executor and a fresh web export. The executor image digest was `sha256:961431db684f56d6c47400415275f8f45b80a9c02aa380b9e7938107044d718e`. Open the web Reader in an iPhone 15 Pro landscape browser harness, pair Reader to the same service and subscribe to `problem.subscribe`. Set RCA_BEARER to the paired desktop bearer in the environment. Use the actual private socket URL and a new queue directory.

```sh
case_dir=docs/plans/rca-reader/captures/native/chrome/flight
wf rca capture --url "$RCA_SOCKET" --directory "$QUEUE" --new "$case_dir/1.png"
# Wait for problem.get to have no working levels, then inspect Reader and thread.transcript.
wf rca capture --url "$RCA_SOCKET" --directory "$QUEUE" "$case_dir/2.png"
# After settlement, send the same image again.
wf rca capture --url "$RCA_SOCKET" --directory "$QUEUE" "$case_dir/2.png"
```

Record receipts, original bytes from `problem.source`, ordered deltas, the first complete base answer and final level settlement separately. Observe changes in Reader status, explanation and code through the browser harness at 125 ms intervals. Reader times are first observed text in the rendered component, which can include content below the fold. They are upper bounds for those text changes. A heading, a problem restatement and stale code do not qualify. `fullCodeStreamMs` measures delivery of the eventual full code block on the public stream. A null means the event was absent or the criterion was unmet. Compare the saved assistant text and reopened chat with the original base answer, byte for byte.
