# Reader verification on 30 December 2026

[Issue 139](https://github.com/nuesslerm/mobile-learning-app/issues/139) · [Plan](spec.md) · [iOS preview](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/c1364bb1-75bd-4ecd-8191-837d9e028184)

**Keep independent answers as the provisional default.** Each strategy delivered two of the original four corrections and both subsequent corrections within budget. The sample cannot establish a winner. Both missed the responsiveness targets. The preview needs a paired RCA service built with the reader changes. The test service ran on the Mac with a local executor and synthetic images. No shared backend was deployed.

## Release check

The [latest iOS update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/c1364bb1-75bd-4ecd-8191-837d9e028184) opens `/reader` on the isolated `reader-139` branch. It includes the [capture queue fix](https://github.com/nuesslerm/mobile-learning-app/commit/ba56d0f040da2dc8306a37f51e6a2ea6730e8bdc). It needs a paired RCA service and executor. The simulator used the local development bundle. No shared backend was deployed.

All 4,126 tracked frontend files in the release archive matched the source commit. The app type check, 36 reader unit tests and 24 mounted reader flows passed against this archive. The metrics receiver accepted `flow-248afbb7d7751a81`. The [queue tests](#reopening-during-a-voice-capture) cover both a live connection and reopening during an audio save. All 24 file links checked on the issue matched their GitHub objects, including 12 recordings. All 14 linked commits were on `dev`.

The iOS manifest identified update `01a2c7bf-53cb-7b66-9683-6cfb0a78373a` on runtime `exposdk:58.0.0`. The manifest and launch bundle both returned HTTP 200. All 18,907,052 bytes matched the local export and the manifest hash. The SHA-256 digest was `3bb469a3030dd066768a1caeba33f6c7978db7e450f05c45e47bd2cf09abab8f`. The bundle contained none of the local test addresses.

Physical dictation and on-device timings remain open. Buoy, USB and Wi-Fi discovery each returned zero phones. Run a spoken follow-up from the selected answer, disconnect after acknowledgement, then reopen both clients. Check for one transcript and one matching answer on the original path. Measure phone paint from submission and cached changes from the tap. Report sample counts, median and p95 by warm and cold runs, including model, load and offline time separately.

### Earlier replay preview

The [earlier iOS update](https://expo.dev/accounts/nuesslerm/projects/mla-tamagui/updates/6f5f8a0f-1540-4815-a008-fddbae3af473) included the chat replay fix. The export used an archive of [the verified dev revision](https://github.com/nuesslerm/mobile-learning-app/commit/47b73b8854be54980f9606cc149b300b3d423f9a) to keep concurrent edits out of the bundle. All 4,139 tracked frontend files matched Git. The app type check, 32 reader unit tests and all 23 mounted reader flows passed against these inputs. The metrics receiver accepted the mounted report `flow-7fa370ed0c696be0`. All 12 linked videos and ten other linked files or revisions matched their hosted Git objects.

Expo printed a Git discovery warning before its JSON, so the publish summary missed the group. The raw Expo result identified iOS update `01a2c7ad-836e-75fd-85b3-323c60dc9590` on runtime `exposdk:58.0.0`. Requesting the group manifest as iOS returned that ID and HTTP 200. Downloading its launch asset with the manifest headers returned HTTP 200. All 18,901,804 bytes matched the local export and the manifest hash. The SHA-256 digest was `ba5ea46a37d74f28e6aa37b95071d495efd5000d1b8dfcb8c3a311a051b592d4`. None of the three local test addresses appeared in the bundle.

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

### Replaying repaired answers in native chat

[Open the corrected question in chat](chat-repair.mp4) shows the iPhone 14 Pro simulator switching from the reader to T3, followed by a separate view of the corrected example in the same thread. The recordings used the local development bundle (runs `run-e9eeac7d827a7924` and `run-5198482c70e758e8`). The simulator cutout obscures a few characters on the left of the chat in landscape. The opening reader view shows the complete paths.

Before the fix, the paired T3 API returned four messages for one question and its manual retry. Reconciliation now uses the settled reader path at the end of replay and keeps streaming the active answer. T3 updates both the message and the corresponding transcript item. The mobile subscription removes the obsolete rows. One user message and one assistant message remained after reopening. The 3,725-character reply matched the reader exactly and the invalid step was gone.

The first cross-check covered 88 of 97 published chats. Six had a successful revision after an initially unavailable approach. Three had a failed revision after a successful one. RCA now chooses the latest usable answer at the tip in both cases. After restarting RCA, all 250 messages in all 97 chats matched the settled path in order and text in both T3 messages and transcript items. Restarting T3 against its existing store and repeating the comparison produced the same result.

All 110 service-core tests, 16 RCA integration flows, 322 T3 flows, six mobile socket tests and 43 mounted chat flows passed. The mounted report was published as `flow-d5af5018af97f942`. Both Rust checks with Clippy and the app type check passed. A development warning about list keys remains in native chat. The iOS run metrics endpoint returned HTTP 400.

## Capture routing

[Voice routing on iPhone 14 Pro Simulator](speech-routing.mp4) uses a synthetic M4A clip, injected at the authenticated speech endpoint. The audio track plays that same clip at submission. The simulator is displaying the live result. The physical iPhone microphone remains untested.

- The desktop sender repeated the Word Ladder II screenshot while the native chat had its first improvement open. RCA acknowledged the existing improvement. Sending a duplicate pair-sum screenshot with a one-time destination returned the existing pair-sum answer. The next default destination was still the Word Ladder improvement.
- In the first speech trial the transcript was correct but the model restated the previous question. RCA now supplies the typed or spoken heading directly and filters out a repeated model heading. The model still writes the answer.
- In the recording the sender captured Q3 as the parent. Whisper.cpp base.en transcribed “What happens if the array is empty?” in 4.34 seconds. The client submitted it twice with one ID and disconnected. Both receipts matched. The reader stayed on Q2 with one unread answer until the learner advanced. The MiniMax M3 alternate started 5.001 seconds after acceptance and finished in 10.46 seconds from acceptance. Both clients stored the same 629-character reply exactly once. The empty input correctly returns an empty list.
- A second post-fix question about constant space reached the same path. The primary won in 9.78 seconds. One optional explanation had no example and failed validation. A valid explanation without a new algorithm is now hidden as a redundant approach. The service tests reproduce both the incorrect heading and the erroneous retry for an unchanged solution.
- The recording covers the reply and navigation. The sender and the speech step ran outside the simulator. The iOS run `run-10eb7634f4a0d0c9` saved its bundle locally and the metrics API returned HTTP 400. The voice changes passed 99 service-core unit tests and Clippy.

### Reopening during a voice capture

A delayed audio file move reproduced an empty outbox after reopening while a screenshot was submitted. The reader now reserves a place for the recording before moving the audio. The next session waits for all previously accepted saves to finish before restoring the queue.

Two tests exercise the real outbox with substitutes for device storage, the filesystem and WebSocket. The first keeps the reader open. The second closes it during the move and opens another session. Both send the spoken question to Q1 before sending the screenshot correction to Q2, even though the newly selected destination is elsewhere. After a lost acknowledgement the reader resends the same capture ID and transcript without transcribing twice. A final reopen finds no pending captures. The mounted reader suite passed 24 tests and published `flow-c45a6cc27d2c0e09`. These checks do not exercise a physical microphone.

## Live generation experiments

[Word Ladder II and cached languages](live-generation.mp4) · [A correction after completion](late-correction.mp4) · [Per-attempt measurements](generation.csv)

The Mac ran one debug RCA instance and one local Docker executor with OpenCode 1.19.0. All images were synthetic. Each trial used one authenticated socket and the same 30-second budget per revision. No captured code ran. The iPhone 14 Pro simulator used a local development bundle. The three Word Ladder clips show submission, inspecting the two paths and then changing language. Menu navigation between clips is omitted. The clips play at normal speed. The iOS harness produced local reports but the metrics endpoint returned HTTP 400.

### Decisions

- **Keep the combined request.** On Word Ladder II, letting a separate transcription compete with the main request started both improvements after 2.47 s. The base finished in 17.22 s versus 22.09 s with a single request. It also claimed that `hit → dot` was valid. A structurally complete but wrong answer fails the comparison. Reversing the order on the smaller pair problem gave 3.43 s versus 4.26 s. T01–T04 used abbreviated prompts before the example checks. Both Word Ladder implementations needed correction. The combined run omitted the start node from its graph. After revising the instructions, the recorded run included it and returned both valid paths. One optimization failed validation and the other ran out of time.
- **Request the selected language first and both in the same response.** T04–T07 and T12–T15 compared Python first and pseudocode first in opposite order. The combined request returned both in all four cases. A second request starting when the first code fence closed supplied both in just one of four runs, even after accepting alternate fence labels. The experimental translation path was removed. Its cost and latency remain in the data.
- **Start a materially different reading early.** T08–T11 used the same ambiguous pair screenshot, in early, deferred, deferred, early order. In all four the first answer returned one pair. A separate conversation returned all pairs. The median time until both were published was 9.86 s early and 11.24 s deferred. All four applied the parent-first publishing rule. Two examples violated their own index rules, one per arm. The subsequent validator rejects reversed indices, wrong sums, duplicates and omissions for explicit zero-based all-pair examples. It checks declared numeric outputs on matching inputs, single-letter transitions, equal path lengths and explicit step and line references. Other claims remain unknown. Passing these checks cannot prove the algorithm.
- **Prefer MiniMax M3.1 Flash on this test service.** T12, T16, T17 and T18 used the same Python-first pair input in Flash, M3, M3, Flash order. Flash-first bases took 6.25 and 4.40 s. M3-first took 11.88 and 10.19 s. In both M3-first cases Flash won from the five-second fallback and neither improvement finished. RCA continues to respect the configured model list. The reader requests the low variant on the two Flash models that advertise it. Provider-side cache state and fleet load are unknown.

### Correcting an answer

The second series started a two-sum problem, submitted an overlapping screenshot during partial code, retried it with the same ID and again under a fresh ID, then changed the return type to all pairs. The correction arrived either 540 ms after the overlap receipts or after the intermediate base finished. Each run checked the selected ID, exactly three source IDs in order, and a single question. No late completion replaced the latest selection. The final code and examples in all four included all three index pairs for `[1,1,1]` and target 2. These four runs supplement the initial eight below.

| Order | Final constraint | First solution | Corrected base from last ack | Calls with cost / attempts |
| --- | --- | ---: | ---: | ---: |
| Independent | After | 5.07 s | 8.08 s | 8 / 12 |
| Steer | After | 5.92 s | 7.89 s | 8 / 12 |
| Steer | Before | 5.60 s | 13.06 s | 5 / 12 |
| Independent | Before | 3.46 s | 9.57 s | 8 / 10 |

Independent workers remain the default. The difference after completion was 0.2 s, and the earlier trials timed out frequently. One sample per timing and strategy cannot establish a general winner. In the recorded after-completion run the superseded code stayed on screen for approximately 8.15 s from the final acknowledgement. There was one visible change from returning a single pair to collecting all pairs. The first line stayed in view. This run began at the top. It does not measure a user who has scrolled into the middle of a function.

### Latency and coverage

Numbers are median / nearest-rank p95 in milliseconds. T12–T18 are the same pair problem on a fresh socket, submitted with the image already encoded. The first request after a service restart counts as cold. The second group used an already running service. Both groups mix routing and language trials. A readable prefix here means at least two lines in the Python block. A missing improvement is excluded from that column only. The misses were both M3-first. Cold and warm refer to the service, not to the app or provider cache.

| Sample | Ack | Task | Solution | Python prefix | Base | First improvement |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Target | 200 | 1500 | 3000 | 5000 | 15000 | 25000 |
| Cold, 3 | 12 / 14 | 4086 / 9717 | 4323 / 9717 | 4534 / 10139 | 6248 / 11879 | 7879 / 8337 (2) |
| Warm, 4 | 12 / 21 | 5641 / 10321 | 5865 / 10558 | 6162 / 10815 | 7941 / 14569 | 11925 / 17773 (3) |
| All, 7 | 12 / 21 | 4086 / 10321 | 4323 / 10558 | 4534 / 10815 | 6248 / 14569 | 8337 / 17773 (5) |

The desktop Word Ladder run started about 1.86 s into the original simulator recording. The observer saw RCA accept work after 144 ms. The video first showed inferred text around 14.07 s, explanation at 14.48 s and readable code at 14.67 s after submission. The observer saw the base finish at 19.16 s. This is one live sample. File creation and the video presentation timestamps give approximate alignment. The language changes took 82 and 92 ms from the first visible press feedback to a changed code pane in the original frames (median 87 ms, p95 92 ms, target 50 ms). Physical tap onset and physical phone rendering remain unmeasured.

The CSV contains 18 single captures and four bursts. The clock for each attempt starts at server acceptance of its revision. The ack column measures the initial submission on the client. Load is the Mac one-minute load average. Blank fields mean no observation. A missing finish or usage report can occur when the worker lost the race, the deadline elapsed or the provider omitted telemetry. Of 118 attempts, 85 reported cost, totaling $0.061725. The remaining 33 costs and the final provider bill are unknown. Offline delay is excluded. No CI or deployment time is included.

### Keeping your place through a correction

[Watch the correction while scrolled into the function](reading-position.mp4). The simulator was reading the path reconstruction step when the desktop removed one word from the list. RCA published a new base in 15.02 seconds. The reader exposed **View update** and kept the old function and explanation visible. Tapping the button showed the new answer on the same question. The shared destination then matched that revision.

The original screenshots from iOS run `run-0cba228c794ccaf0` had the same pixel digest in a 950 × 760 area of the code pane at x 220, y 110 in landscape before submission, after publication and before accepting the change. The digest changed after the tap. This was one live correction on an iPhone 14 Pro simulator. Another run without interaction updated in place. The mounted route caught the original jump and then passed all three scenarios in published flow `flow-9c4ddd02e8f71702`. A separate cache test restored the held optimization, its sources and its question destination. The simulator metrics endpoint still returned HTTP 400. The route report posted successfully.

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

## Recovering at the deadline

The combined controlled-clock test first reproduced a missing optimization at 29 seconds. RCA had waited for a diagram repair before allowing the completed approach to publish. A second failure showed that an empty timed-out reply counted as a duplicate.

RCA now records `base_complete` when the required answer, code and complexity are present. Optional sections can still appear in `missing`. The reader keeps the code available and offers retry for a missing section. Retrying an incomplete example preserves the existing Python and steps.

| Time after acceptance | Observed result |
| --- | --- |
| 1 s | The base has valid Python and an invalid diagram. A repair starts. |
| 25 s | The first improvement finishes and is published. |
| 29 s | A repeat submission returns the same receipt. The restored snapshot has the base and first improvement. A separate request starts. |
| 30.1 s | The base remains usable. Only the example needs repair. The final improvement has timed out. |
| 32 s | The unrelated request finishes. |
| 42 s | No late output modified any of the original three records. |

The service used a controlled provider and clock. The mounted reader accepted a completed answer with a retryable example and cleared the warning after repair. All 106 service-core tests, 32 reader unit tests and three mounted flows passed. The flow report was published as `flow-0194e5d6700c6274`. Clippy and the app type check passed.

### Repairing a known example

[Live error and manual retry](example-repair.mp4) joins two iPhone 14 Pro simulator recordings. MiniMax M3.1 Flash produced code and an impossible step, `lot → dog`, in the second path. The desktop received its acknowledgement at 131 ms. First solution content arrived at 21.88 s and code at 22.13 s. The validator rejected the example. Neither the provider repair nor either optional improvement finished in budget.

After a service restart with the deterministic repair installed, tapping **Retry** on the saved answer produced `lot → log → cog`. A fresh RCA read returned both shortest paths, one original source, the same answer ID, generation 2 and no missing sections. Removing the Example section from each version yielded identical text. A new T3 read also returned the corrected text, but replay included the previous attempt as an additional question. The [chat replay check](#replaying-repaired-answers-in-native-chat) covers the fix.

For explicit one-letter transformations the checker compares every recognized transition, path length and number of unique paths against a breadth-first search of at most 64 supplied words. It reconstructs at most 16 tied paths of at most 24 words for unambiguous lists. Unknown results stay distinct from contradictions. No captured program runs. A controlled optimization test verified three generation calls with no extra model repair. All 109 service-core tests and 16 RCA integration flows passed, along with Clippy. The metrics receiver rejected the iOS run rows with HTTP 400. The video combines runs `run-9b602fcf396414a2` and `run-80aec3c698add478`.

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
- The earlier iOS update was served with HTTP 200 on the isolated `reader-139` branch at [the tested revision](https://github.com/nuesslerm/mobile-learning-app/commit/97f6a5af591b1e02216edc7ab7d550a6ee5b0ac0). The simulator recordings used the local development bundle. No physical phone was connected for dictation.
- Remaining release checks include a physical-device dictation run, physical phone paint and scroll measurements, and provider billing for calls with missing usage. The flowchart validator supports simple directed graphs. It does not cover the full Mermaid grammar.
