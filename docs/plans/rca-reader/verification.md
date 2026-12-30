# Reader verification on 30 December 2026

[Issue 139](https://github.com/nuesslerm/mobile-learning-app/issues/139) · [Plan](spec.md) · [iOS preview](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/b47b754b-bec6-41c2-9e02-26828f5ac497)

**Keep independent answers as the provisional default.** Each strategy delivered two of four corrections within its budget. The sample cannot establish a winner. Both missed the responsiveness targets. The preview needs a paired RCA service built with the reader changes. The test service ran on the Mac with a local executor and synthetic images. No shared backend was deployed.

## What was recorded

- [First capture and follow-up](iphone-14-pro.mp4) shows the iPhone 14 Pro simulator in landscape. The desktop sender exited after acknowledgement. The first reader delta arrived 10.91 s after acceptance and the agent chat delta at 11.13 s. The base finished at 12.83 s. Both streams matched for the original answer and follow-up. The reader stayed on question one when question two arrived.
- [Restore and inspect Sources](recovery.mp4) shows the original image, a relaunch and the same image next to the restored code. The iOS run passed as `run-d7ce4741bfee8a8e`. Separate tests cover malformed Python, interrupted Mermaid flowcharts, invalid Focus metadata, duplicate frames, reconnect gaps and repairing a failed part without replacing working code.
- [Word Ladder II and out-of-order reading](word-ladder.mp4) uses the desktop sender, RCA, its executor and the iPhone 14 Pro simulator with scripted model output. In run `run-0a2728316471b9ea`, two improvements kept Q1 at 1/1. The count and example arrived at 1/2 and 1/3. Opening the example, its optimization and then the count produced unread totals of 1 → 2 → 1 → 1 → 0 across the five events. A separate socket verified every selection and read marker. Relaunch returned to the count at 2/3. This exercises the conversation and screen behavior. Live Word Ladder II runs also timed out at 30 seconds, including the last Flash run before any solution text arrived.
- [Capture strategies side by side](capture-comparison.mp4) shows the last two trials, recorded sequentially and aligned at submission. The top holds its last frame at the end so the bottom can reach the timeout. The simulator run `run-58e64d6b6b26035a` recorded both outcomes. Its pass means the harness captured both arms, including the failed answer below. The metrics service rejected the iOS run rows with HTTP 400. The recordings here are independent of that service.

The authenticated mobile orchestration socket restored six messages from the agent store. The TypeScript client schemas accepted the list, thread and command receipt. Repeating the same message ID produced one new turn. The first mobile chat prefix arrived at 8.06 s, followed by a 922-character answer identical to the reader at 9.20 s. This verifies the mobile protocol. The native chat screen still needs a walkthrough.

## Ordinary chat and the reader

The native chat uses the T3 mapper. The earlier socket check reached RCA directly. On a new pairing the mapper initially showed no chats even though the service listed 36 threads. After the fix the same checkout showed 26 published chats, including the Word Ladder II paths. A repeat lookup produced the same IDs. The search results grouped the two Q1 improvements and the Q3 branch beneath their root.

- Opening the first Word Ladder II improvement in Expo Go on the iPhone 14 Pro simulator selected that level in `problem.destination`. Its chat contained only Q1. The Q3 improvement inherited Q1 and Q2.
- [Ordinary chat](native-chat.mp4) shows a real MiniMax M3.1 Flash answer to a synthetic pair-sum screenshot and the learner asking “Why start j after i?” through the native composer. The initial solution took 17.78 seconds. The reply started streaming at 14.87 seconds and completed at 16.63 seconds from acceptance. Both optional improvements timed out. The authenticated T3 history contained exactly four messages. Each assistant message matched the reader text byte for byte, 1,170 and 695 characters respectively.
- [Reader resume](reader-resume.mp4) shows 1 of 2 with one unread answer, a tap to 2 of 2 and the same page after relaunch. The service and mapper retained the selected Q2 and both messages after restarting RCA. The reader and chat used separate credentials on the same local service.

Verification covered 97 service-core unit tests, 321 T3 mapper flows and 43 mounted chat flows, including the selection and discovery checks. The chat package typecheck passed. The flow runner published `flow-06ee10d11d380439` after the final selection change. Run the mounted chat suite with `wf flow run --app mla-tamagui/features/coding-agent src/ui/__tests__/T3Mobile.flow.test.tsx --publish --json`. The app-level runner excludes feature packages.

These are two clips from the same conversation. Loading SecureStore took 34 seconds during the cold development bundle load and exceeded the initial 25-second navigation check. The next 9-second check timed out with the correct 1 of 2 already in the saved screenshot and accessibility tree. The second clip starts after loading. Expo Go opened the library on relaunch, so the reader deep link was opened again. The device harness recorded a pass for the resume run (`run-817999fc1890889f`). Its metrics upload returned HTTP 400. The recordings here are the evidence. A React list-key warning appeared when opening chat in development.

## Capture routing

[Voice routing on iPhone 14 Pro Simulator](speech-routing.mp4) uses a synthetic M4A clip, injected at the authenticated speech endpoint. The audio track plays that same clip at submission. The simulator is displaying the live result. The physical iPhone microphone remains untested.

- The desktop sender repeated the Word Ladder II screenshot while the native chat had its first improvement open. RCA acknowledged the existing improvement. Sending a duplicate pair-sum screenshot with a one-time destination returned the existing pair-sum answer. The next default destination was still the Word Ladder improvement.
- In the first speech trial the transcript was correct but the model restated the previous question. RCA now supplies the typed or spoken heading directly and filters out a repeated model heading. The model still writes the answer.
- In the recording the sender captured Q3 as the parent. Whisper.cpp base.en transcribed “What happens if the array is empty?” in 4.34 seconds. The client submitted it twice with one ID and disconnected. Both receipts matched. The reader stayed on Q2 with one unread answer until the learner advanced. The MiniMax M3 alternate started 5.001 seconds after acceptance and finished in 10.46 seconds from acceptance. Both clients stored the same 629-character reply exactly once. The empty input correctly returns an empty list.
- A second post-fix question about constant space reached the same path. The primary won in 9.78 seconds. One optional explanation had no example and failed validation. A valid explanation without a new algorithm is now hidden as a redundant approach. The service tests reproduce both the incorrect heading and the erroneous retry for an unchanged solution.
- The recording covers the reply and navigation. The sender and the speech step ran outside the simulator. The iOS run `run-10eb7634f4a0d0c9` saved its bundle locally and the metrics API returned HTTP 400. The voice changes passed 99 service-core unit tests and Clippy.

## Capture comparison

Each run submitted the same first-pair screenshot, overlapping example and final correction to return every matching index pair. The client also resent the middle ID and sent the same bytes with a different ID. All eight final snapshots contained three distinct sources on one question. Each completed correction gave `[[0, 1], [0, 2], [1, 2]]` for `[1, 1, 1]` and target `2`. This was checked against the expected result without running generated code.

All times are seconds. The client clock starts before connecting to the local authenticated socket. The last column starts at acknowledgement of the correction. A dash means no useful text arrived. A timeout counts as a failure even if an earlier answer was visible.

| Pair | Strategy in run order | First receipt | Task prefix | Answer prefix | Code prefix | Complete correction |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Steer | 0.024 | 16.45 | 17.01 | 17.01 | Timeout |
| 1 | Independent | 0.042 | 5.79 | 6.06 | 6.29 | 12.73 |
| 2 | Independent | 0.061 | 17.43 | 17.67 | 17.85 | Timeout |
| 2 | Steer | 0.057 | 8.60 | 8.86 | 9.08 | 21.30 |
| 3 | Steer | 0.069 | 6.65 | 6.92 | 7.12 | 16.50 |
| 3 | Independent | 0.075 | 9.88 | 10.13 | 10.36 | Timeout |
| 4 | Independent | 0.084 | 16.96 | 17.19 | 17.19 | 19.48 |
| 4 | Steer | 0.108 | — | — | — | Timeout |

MiniMax M3.1 Flash ran with a maximum of three candidate approaches per revision. Each revision had its own 30-second budget. A steering prompt reused the previous live session for its level when available. Independent prompts received the evidence and whatever the predecessor had published. Between the first and second pairs we changed steering completion to recognize an individual finished message before the session goes idle. The first pair is exploratory. Results below include all attempts and use the nearest-rank p95 for observed values only.

| Metric | Steer median / p95 (n) | Independent median / p95 (n) |
| --- | ---: | ---: |
| Receipt | 0.063 / 0.108 (4) | 0.068 / 0.084 (4) |
| Task prefix | 8.60 / 16.45 (3) | 13.42 / 17.43 (4) |
| First answer text | 8.86 / 17.01 (3) | 13.66 / 17.67 (4) |
| Code prefix | 9.08 / 17.01 (3) | 13.78 / 17.85 (4) |
| Completed correction | 18.90 / 21.30 (2) | 16.11 / 19.48 (2) |

A prefix can be a few characters. These measurements do not establish phone paint, readability or correctness at first display. An independent run published one meaningful optimization at 21.43 s from first submission. The model grouped indices by value to avoid checking every pair. No other burst published an optimization. Provider load, cold versus warm cache, billable calls and cost were unavailable. Reporting zero cost would be misleading.

## Reading saved evidence

A single debug RCA instance on the Mac served the same 89,288-byte Word Ladder image via a local authenticated `problem.source` socket. Each read checked the exact bytes. An existing reader store contained 173 answer records, 48 images and 33 problem scopes. Splitting the evidence by problem reduced the conversation index from 3,556,792 to 152,200 bytes. A full comparison of the decoded index and evidence matched the original store on both startup and restart. An automated failure case also checked that a failed split leaves the original intact.

| Storage | First read | Warm median | Warm p95 | Warm reads |
| --- | ---: | ---: | ---: | ---: |
| Shared JSON | 16.1 ms | 14.1 ms | 14.4 ms | 20 |
| Separate files per problem | 3.2 ms | 2.65 ms | 3.0 ms | 20 |
| Same files after restart | 3.3 ms | 2.7 ms | 3.0 ms | 20 |

The first sample uses an established socket. These are storage and transport timings. They exclude the model and phone rendering. In the next live Word Ladder II submission, the desktop observer saw a working revision at 107 ms. The primary started 9 ms after RCA acceptance. The alternate started at 5.002 seconds. Neither produced text. Both executor sessions logged cancellation and abort within 60 ms of the 30-second cutoff. The earlier, much later abort remains a separate observation.

## Measuring model attempts

The service emits one `reader.model_attempt` event when a reader call ends or is dropped. Group by answer ID, generation and level. The event records model, repair flag, prompt acknowledgement and provider completion. Times are milliseconds from the start of capture handling. Each section starts when its heading is recognized. Its first content and the next heading or normal end mark the other two times. An interrupted section has no finish time. Only reported input tokens, output tokens and cost are logged. These measurements omit capture and response text. A reported provider cost is not a verified bill.

A separate live Word Ladder II probe used M3.1 Flash with M3 as the alternate. Both prompts were accepted. RCA launched the alternate at 5,001 ms. Neither emitted solution text, and RCA stopped accepting their output at its deadline. The executor logged cancellation about 58 seconds after submission. The first small control during this stall failed to open provider sessions. A service deadline cannot guarantee that an unresponsive executor has stopped or that billing has ended.

After the executor recovered, a second small control returned a base answer. Flash won. M3 started at 5,000 ms and stopped locally at 17,423 ms. Both higher levels began at 17,423 ms and timed out. Four prompts were accepted in total. The completed call reported 2,466 input and 319 output tokens with a cost field of 0.00116442. The other three calls did not report usage. The table shows actual service events for this one completed call, separate from the paired comparison.

| Section | Start (ms) | First content (ms) | Finish (ms) |
| --- | ---: | ---: | ---: |
| Question | 16,934 | 16,934 | 17,406 |
| Answer | 17,406 | 17,406 | 17,657 |
| Code | 17,657 | 17,657 | 18,619 |
| Example | 18,619 | 18,619 | 19,177 |
| Takeaway | 19,177 | 19,177 | 19,226 |
| Walkthrough | 19,226 | 19,226 | 19,521 |
| Cost | 19,521 | 19,521 | 19,671 |

## Reproduction and limits

Use a paired test service with the executor enabled. Submit a synthetic screenshot with `wf rca capture --new --url <socket-origin> <file>` and the device bearer in `RCA_BEARER`. A second capture uses the selected answer. Pass `--at <answer-id>` for a one-off target. Use `--watch` to refresh the destination and resend queued captures, or `--flush` to drain once. The experimental socket field `steer: true` belongs on each submission of a steering run, including the initial capture.

- The reader shares RCA state across mobile chat and the agent API. Mobile chat requires a configured server secret. Anonymous orchestration connections cannot read paired problems.
- The mounted reader flows `flow-e6c4919574ef2f64` passed, including Word Ladder II, a partial function, mid-sentence rendering and removal of a superseded retry banner. The desktop flow launched separate processes offline, deleted the original image and verified the private queue retained the evidence and its destination.
- A controlled service test replayed two queued corrections to Q1 after Q2 existed and another problem was selected. It dropped the first receipt and finished the newer correction first. All three approaches retained exactly the two new sources in order. The selected problem and Q2 remained intact. A new request at Q1 forked correctly. Typed and spoken follow-ups on screenshot problems now schedule eligible improvements without requiring a keyword.
- The live agent lifecycle test archived and restored the problem, then permanently deleted it mid-generation. The image was available while archived. Replay and late output did not restore the deleted problem.
- The iOS update was served with HTTP 200 on the isolated `reader-139` branch at [the tested revision](https://github.com/nuesslerm/mobile-learning-app/commit/97f6a5af591b1e02216edc7ab7d550a6ee5b0ac0). The simulator recordings used the local development bundle. No physical phone was connected for dictation.
- Remaining release checks include a physical-device dictation run, a complete Word Ladder II answer from the live provider, provider cost and load, phone paint and scroll measurements, and controlled comparisons of interpretation, translation and alternate-request scheduling. The flowchart validator supports simple directed graphs. It does not cover the full Mermaid grammar.
