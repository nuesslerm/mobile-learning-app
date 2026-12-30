# Device input verification

## Local service and queue

Recorded on 30 December 2026 on macOS with the debug `wf` binary, macOS speech synthesis, AppKit and FFmpeg. These are CLI integration runs against a real temporary service. An independent HTTP client plays the part of the device. No device harness, transcription or inference provider participated. The tested revision is the commit containing these recordings, pinned on [issue 142](https://github.com/nuesslerm/mobile-learning-app/issues/142).

The recordings replay timestamped output from the CLI and the HTTP client, slowed for reading. Elapsed times appear on the left. The client summarizes JSON, omits private fields and abbreviates IDs. The [receipts](receipts.json) keep the full content digests, occurrence IDs and event timestamps.

| Recording | What passed |
|---|---|
| [Service and isolation](fixture-service.mp4) | Synthesized two different AAC clips, a PNG and an H.264 video. FFprobe identified each format. The repeated clip had identical bytes. Two simultaneous reads matched the two existing local files byte for byte. Both reused pairing codes and a foreign read, write and history request returned 401. One session ended and the other expired after four seconds. Both rejected further access and all four session credential files were gone. |
| [Queues and waits](fixture-events.mp4) | A standalone Lua script replaced a pending recording, appended two more and observed one cancellation between two successful recordings. A 120 ms completion wait returned a diagnostic in 195 ms including CLI startup. A second wait observed the completed event. Clipboard text and two photos in reverse filename order came back intact. Six history entries and one deliberately unused clipboard input remained. |

### Reproduce

From the repository root run `wf run clis/fixtures`. The [flow suite](../../../clis/fixtures/tests/flow.rs) runs a temporary service for each case and checks the public CLI, Lua and HTTP contract. The four flows cover generation and caching, cross-session access and cleanup, ordered delivery with waits and cancellation, and explicit failures with atomic replacement. The [CLI reference](../../reference/wf-cli.md#wf-fixtures) also shows how to use the service by hand.

These runs prove input delivery and reporting. They do not measure microphone quality or exercise the reader. Simulator and browser verification have separate acceptance criteria.
