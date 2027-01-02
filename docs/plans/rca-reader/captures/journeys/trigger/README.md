# CMLA debug trigger check

[Original Chrome Playground recording](../../expanded/recordings/chrome-join.mp4) · [Hosted iPhone run](hosted.mp4) · [Six receipts and readbacks](results.json) · [Build and reproduce](../../../../../../clis/cmla/README.md#replay-one-capture-without-taking-focus)

The native test client ran without opening a browser or sending a keystroke. The source recording predates these runs. This preflight uses one recorded view twice to check repeat behavior. The two-view Reader journeys are separate.

Given the first Chrome `join` view under `set` in the [acquisition manifest](../../expanded/acquisition.json), take the two files from the same hybrid acquisition. Submit each configuration through `wf rca capture --cmla-fixture` with a paired test bearer, first with `--new`, then with the same files after settlement. Check the returned capture ID against `problem.get`. Inspect the saved AX document and use `problem.source` to compare the original PNG bytes. Expect a single source, one generation and the same thread and response after the second receipt.

| Files | RCA target | First / repeat command time | Base answer |
| --- | --- | ---: | --- |
| AX | Local | 555 / 355 ms | Complete, 5,987 characters |
| PNG | Local | 1,155 / 519 ms | Complete, 4,391 characters |
| Both | Hosted Mac, loopback from test client | 499 / 507 ms | Failed, zero characters |

All six submissions reached RCA. Each repeat used a fresh ID and returned the first receipt. All three source comparisons passed. The times include starting the CLI, native client, local I/O and socket delivery. They exclude inference. One pair per mode is a smoke check.

**Hosted generation failed.** The landscape iPhone 17 showed the retry message and a single grouped source with both channels. The service recorded no first delta for either MiniMax M3.1 Flash or M3 before their 30.06 s and 30.07 s deadlines. The hosted report establishes delivery and the failure state only. The video is a reduced-size copy. The published run ID and original recording digest are in the result file.

The existing ten Swift behavior groups and all three capture flow tests passed on macOS, including the loopback test of the Swift sender, invalid fixture inputs and queue isolation. A separate release build succeeded without the debug entry point.
