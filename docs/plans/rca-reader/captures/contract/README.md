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

## Private hosted verification

The ARM64 RCA service ran at [73e66430e](https://github.com/nuesslerm/mobile-learning-app/commit/73e66430ef72b4e2d34f44190844483d94c6e65b) in a dedicated OrbStack stack on the Mac. The deployed service and attached [executor](https://github.com/nuesslerm/mobile-learning-app/commit/0757f8ed08ecfd32eabde79d1adf416adad49a56) ran in separate containers. The web harness paired over private Tailscale HTTPS. The desktop sender and observer used the authenticated secure WebSocket. A second tailnet node independently returned the same revision from the health endpoint. [Service identity and results](hosted.json) · [Hosted CI](https://github.com/nuesslerm/mobile-learning-app/actions/runs/52908106730)

- [Screenshot](hosted-screenshot.mp4) gave A → B → D and €5 in 8.37 seconds.
- [AX](hosted-ax.mp4) excluded B and identified the missing fares in 14.68 seconds.
- [Hybrid](hosted-hybrid.mp4) combined both facts and returned A → C → D and €11 in 10.31 seconds.
- [Repeat](hosted-repeat.mp4) returned the same receipt in 23 ms. No event, generation change, second source or chat change followed.
- [Sources](hosted-sources.mp4) kept the closure text and original map in one card. The same byte and field comparisons used for local verification passed.

The first harness launch hit a shared export that had been replaced and could not pair. The verified run used an isolated copy of the test export. The [first hosted trial](hosted-diagnostic.json) reproduced the cold failure with the image first, including the subsequent fetch errors. The comparison above used the same executor after its cancellation and cleanup completed. The two environments reproduced this failure independently. Keep it separate from the 1 MiB transport defect and from steady-state inference times. These trials used the original executor and a small diagram.

## Full-window transport regression

The [baseline](../replay/README.md) isolated a second problem with larger inputs. The [request parser change](https://github.com/nuesslerm/mobile-learning-app/commit/f595f7d09c8f38571769a1233b289ef488d47f0a) and [exec-proc 0.1.2 release](https://github.com/nuesslerm/mobile-learning-app/commit/2ab2fbb01e0042c8fb670839646143ba39fd1af3) allow at most 15 MiB in a single asynchronous prompt with inline PNG, JPEG or WebP data. Other content keeps the 1 MiB budget. Stdin sessions still enforce their original line limit even when sent a valid image request.

- The original parser accepted 7 of 24 minimal envelopes made from the native archive. The revised parser accepted all 24. This is a transport result. It cannot establish answer correctness.
- The executor flow originally returned InvalidArgs for two 800,000-byte image payloads. The released parser and updated executor passed the same flow through the scripted OpenCode HTTP server and a separate refusal test through a real stdin pipe.
- 15 library tests and 30 executor unit tests passed, with one ignored executor test. Both targeted flow tests passed using the locked registry release. The evidence suite passed 32 checks including the four contract checks in [contract.test.mts](contract.test.mts).

### Full executor verification

The [hosted flow](https://github.com/nuesslerm/mobile-learning-app/actions/runs/52909774385/job/163806625296) caught a diagnostic change for multiline input. The [regression fix](https://github.com/nuesslerm/mobile-learning-app/commit/2ba902b54162caed912af3c4247f43e0c1b4a92b) preserves the recorded refusal. The new library test reproduced the failure before the fix. All 16 library tests passed afterward. The executor now pins the [0.1.3 release](https://github.com/nuesslerm/mobile-learning-app/commit/a02f1a4817eb5759cb0b7ac9f28016859706a5d7).

- The macOS run passed 30 unit tests and 166 flows. One of each was ignored. Seven flows failed. Their assumptions include Linux process metadata in `/proc`, an existing `/etc/hostname`, and Linux Control-click behavior. No recorded expectations changed.
- A separate Debian Bookworm ARM64 container with Chromium and the released registry package passed 173 flows with one ignored in 69.91 seconds. This includes all recorded exchanges and the large image and stdin cases. The first container setup kept Cargo registry fixtures only in a build cache, so ten fixture-dependent checks could not load their inputs. Including those published test files in the runtime image resolved that setup problem.
