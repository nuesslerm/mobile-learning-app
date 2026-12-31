# C1 · One desktop capture, two originals

The [map](route.png) contains four fares. The [accessibility document](document.json) supplies an offscreen closure. These are authored service fixtures. The [map source](route.svg) renders with `rsvg-convert route.svg -o route.png`. There is no answer key in either input.

## Local service and landscape web Reader

| Input | Observation | Base complete | Recording |
| --- | --- | ---: | --- |
| Image only | A → B → D for €5 | 12.56 s | [Screenshot](local-screenshot.mp4) |
| Document only | Identified the missing fares and connections | 10.79 s | [AX](local-ax.mp4) |
| Both | Excluded closed B and chose A → C → D for €11 | 10.30 s | [Hybrid](local-hybrid.mp4) |
| Same paired request | Same receipt in 4 ms, zero events and unchanged saved chat | — | [Repeat](local-repeat.mp4) |
| Inspect the paired answer | One card contains the document text and the map | — | [Sources](local-sources.mp4) |

[Successful run details](local.json) include receipt identities, model settings, source hashes, publication IDs, timings, answer excerpts, saved text hashes and movie hashes. The local service ran with an attached Docker executor and real inference. The client was the local Expo web export on the landscape iPhone 15 Pro browser harness. The image was recovered byte for byte with `problem.source` and the structured text matched every field in `problem.get`. Each saved assistant message from `thread.transcript` matched the complete base answer. Alternate approaches can finish later.

[Cold trial](diagnostic.json) preserves an initial failure. The first AX request reached the provider but hit the 30 second Reader deadline. The executor became unresponsive and the next two requests failed with fetch errors. Executor logs showed late cancellations and failed writes to deleted sessions. After the process resumed serving requests, the warm comparison started with the image control in a new problem and kept the same input bytes, model settings and deadline. This establishes that the contract works. The cold failure remains a reliability issue. These samples do not establish a default mode.

## Exercise the public contract

Use an isolated paired desktop and observer. Subscribe with `problem.subscribe`. Send a single `problem.capture` with these parameters, replacing the example AX blocks with the contents of [document.json](document.json) and the image placeholder with the base64 encoding of [route.png](route.png).

```json
{
  "id": "route-3",
  "mode": "new",
  "sources": [{
    "id": "route-3",
    "at": 1798694326991,
    "text": "Route planner",
    "kind": "image",
    "image": "data:image/png;base64,<PNG>",
    "desktop": {
      "requested": "hybrid",
      "sequence": 3,
      "ax": {
        "scope": "document",
        "blocks": [{ "role": "AXHeading", "text": "Find the cheapest route from A to D." }]
      }
    }
  }]
}
```

- A press has one source with the same stable ID, a positive sequence, a timestamp in milliseconds and a label. For a revision send `mode` equal to `revise` and the bound `parent` answer ID.
- For an image control use `requested` equal to `screenshot` and omit `ax`. For a text control use `requested` equal to `ax`, set the source kind to `ax` and omit the image. Use distinct new IDs. Hybrid permits either missing input and exposes the partial result. A request missing both is rejected.
- Send ordered role and text blocks with `document` or `visible` scope. Keep repeated lines and indentation. The limit is 2,048 blocks and 128 KiB of role and text combined. Use a single original window image under the existing image limit.
- Wait for terminal answers by observing events and `problem.get`. Compare the saved base text with the reopened transcript. Retrieve the image using the answer ID and source ID. Resend the exact same request. Check the receipt, source count, generation, events and transcript again.

Service tests exercise all five delivered combinations and reject invalid pairings. Reader tests cover the reopened projection. The pre-change service returned INVALID_PARAMS for the desktop field and the pre-change client discarded that field. The local suite passed 114 service tests, 39 Reader unit tests and the app type check. This fixture isolates the service contract. Installed shortcuts and the browser comparison have separate acceptance criteria.
