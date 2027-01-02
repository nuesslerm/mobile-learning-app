# RCA support for the landscape reader

This implementation plan covers the backend for [issue 138](https://github.com/nuesslerm/mobile-learning-app/issues/138). The [reader specification](../landscape-reader/spec.md) defines the interactions. [Conversation history](../../adr/0002-linear-reader-history-and-rca-forks.md), [question numbering](../../adr/0006-number-questions-on-each-reader-path.md) and [RCA ownership](../../adr/0008-keep-reader-conversations-in-rca.md) govern both surfaces.

## Pairing a phone

For the public Reader, set `EXPO_PUBLIC_READER_URL` from `wf secret get RCA_READER_ORIGIN` when starting Expo or publishing an update. Use the same origin for the Mac listener and CMLA package. The app fixes the address at build time. An unenrolled phone needs the Reader password once. After enrollment Reader reconnects with its saved device token. The plug offers **Reconnect** and **Disconnect** without prompting again. A public build contains no password.

For a tailnet build, open the configured iOS Reader with Tailscale on. It restores its device token from Keychain or pairs automatically with the Mac. It retries when the Mac is unreachable. The plug shows the connection and running version. **Reconnect** reopens the stream and **Disconnect** pauses it until reconnect or the next launch.

Set the iOS build's `EXPO_PUBLIC_READER_URL` to the Mac's Tailscale Serve HTTPS address. On the Mac, bind RCA to `RCA_BIND=127.0.0.1` and set `RCA_READER_TAILSCALE_LOGIN` to the exact permitted account login. Only enable this on a trusted host where Tailscale Serve is the sole proxy to the loopback listener. Local processes are trusted. Serve supplies the identity header. Every device with that login and access to the service can obtain its own token. To remove a device, remove its tailnet access and revoke its bearer.

### Manual pairing on builds without an automatic endpoint

In Reader, minimize any open explanation and tap the plug. Choose **Pair with password**. Confirm the HTTPS address of your Mac before entering the password. On the Mac, run `wf secret get RCA_READER_PASSWORD` in a private terminal. **Reconnect** reuses the saved device token.

To enable this on an RCA deployment, set `RCA_READER_PASSWORD` from the vault on the service process only. Use at least 20 random characters distinct from the service secret. Restart the service after changing it. An unset password disables this method. Each successful pairing issues a separate bearer. Rotating the password leaves existing devices connected, so revoke a lost device's bearer separately.

For one-time pairing, `wf rca pair --reader` copies an invitation. Add `--show` to display the address and code in the terminal instead. Choose **Enter one-time code** and use it within five minutes.

## What the learner should be able to do

Send a Word Ladder II screenshot from a desktop to a chosen problem and path. Watch the inferred task appear on the phone, followed by whichever is usable first, code or explanation. Lock the phone while RCA works. Continue in regular RCA chat and return to the same material on a freshly installed reader.

## Agreed scope

- Give the reader typed operations that reuse RCA authentication, attachments, model execution and events. Every problem must be available as a persistent discussion in ordinary RCA chat.
- Support desktop and phone input with one active capture device at a time. Cross-device ordering is outside the MVP. Bind each submission to its intended context before processing. A later selection change cannot redirect it.
- Keep processing through disconnection. Persist results and replay missed updates. The reader never cancels generation. Cache material on the phone for immediate and offline reading.
- Run applicable optimizations alongside the base answer. Publish the base first. Measure elapsed time from capture acceptance to inferred task, first usable code, first usable explanation and each available optimization separately.

## Threads in regular chat

Name the root thread after the inferred problem. Show nested forks within ordinary chat at the question where they diverge. Keep the existing chat list and search. Each published approach is independently resumable even before the learner opens it. Ordinary follow-ups stay in their thread. Explicit **New question** branches from the selected answer, even at the tip.

| Thread | Inherits | First answer of its own |
| --- | --- | --- |
| Word Ladder II | Initial evidence | Q1. Find every shortest path by copying paths |
| Parent links, an optimization of Q1 | Same question and evidence | Q1. Find every shortest path using parent links |
| Count only, a new question from Parent links | Parent links through Q1 | Q2. How many shortest paths are there? |
| Trace the count, a new question from Count only | Parent links Q1 and Count only Q2 | Q3. Why does this input give two? |

If Original later gets its own Q2, none of these nested threads inherit it. Opening Parent links marks Q1 read once. Creating a fork never advances the parent counter.

RCA's [thread.fork](../../../libraries/agent-api/agent-api-agent/src/domain/lifecycle/params.rs) includes the selected completed turn. That suits a conversation fork. For an optimization, preserve the prefix before the answer and reuse the question with a different solution. Test Q1 explicitly because it has no preceding turn.

Archive a problem by default. Retain the original screenshots for the life of the problem, including while archived. Explicit permanent deletion removes the problem and its captures. Prevent late results from restoring deleted material. Reflect either action in both surfaces.

Start the RCA-backed reader with fresh history. Leave legacy local records untouched. Do not import them or build a compatibility reader.

## Work after the reader leaves

Switching paths or problems, closing the reader and disconnecting only affect what the client follows. Offer no reader cancellation action. RCA lets work finish in the background or expire under a short reader-specific deadline. Superseded output cannot replace a newer revision. Independent workers in experiment B can still finish. If RCA interrupts work before a new branch has a successful answer, keep that empty branch out of History. Preserve completed answers and unrelated work.

Test by starting a question, switching problems, disconnecting and returning. Verify the answer remains on its original path. Repeat with a service interruption and with permanent deletion before a late result arrives.

## Shared answers and capture destination

Every learner message in a problem thread produces a reader-compatible answer. For “Why use a set here?”, reference the current solution version and focus the explanation on the relevant operations. Generate new code only when needed. Optimize the structured response for early delivery. Both clients parse it and handle layout and readability locally. Keep internal prompts, retries and model work out of the visible discussion.

Selecting a problem, question or optimization changes the shared destination for desktop shortcuts. Previewing History, inspecting Sources and scrolling leave it unchanged. An explicit destination overrides it for one submission. If a new request targets an older question with later answers, fork there automatically. Extra evidence alone revises that question without disturbing its descendants.

### Capture choices

Choose the [capture action and source](../landscape-reader/spec.md#analysis-and-follow-ups) in sequence. Bind the action and destination at the first step for local microphone, camera, photo library and clipboard input.

Desktop capture operates independently of the reader menu. **Screenshot** only explains the shortcut. There is no pending action, expiry timer or desktop acknowledgement for the hint. Bind the destination at capture time using the existing selection and override rules. For [CMLA](browser-capture.md#what-cmla-sends), apply the screenshot interpretation and revision rules to a single desktop capture, whether it contains AX text, an image or both.

Send a desktop capture without opening the menu. Repeat from the same starting state after tapping **Screenshot** under each action. Verify identical routing and no extra problem, question or fork caused by the menu. Change the selected answer before using the shortcut and verify the current destination applies. For the RCA desktop sender, repeat offline and confirm a queued capture retains its original destination after reconnect.

For **Follow-up**, RCA determines whether the content requests an answer or adds evidence, regardless of the source. For example, a photo of “Why does this use a queue?” asks a question. Spoken words supplying the missing input limit can revise the current answer. Test both against the latest entry and against an older entry with a completed successor. **New question** always forks and **New problem** always starts fresh.

### Offline capture

These queue rules apply to the existing RCA desktop sender. [CMLA submissions](browser-capture.md#delivery-and-failures) can be lost before RCA accepts them. Once accepted, the same server-side persistence and ordering rules apply to both senders.

At capture time, persist a stable capture ID, device-local sequence, timestamp, evidence and the last known destination including path, question and solution version. If there is no active problem, assign a provisional problem ID shared by subsequent captures until an explicit switch. Bind queued work to that destination even when the learner navigates elsewhere. No cross-device timestamp reconciliation is needed.

Submit automatically on reconnect in capture order. Retain each item until RCA acknowledges durable receipt. Deduplicate by capture ID on retry. Process concurrently and reconcile by source sequence even when extraction completes out of order. Never redirect a capture whose destination was permanently deleted.

Test by queuing two screenshots offline on Q1 while Q2 exists, selecting a different problem, relaunching and reconnecting. Lose the first acknowledgement and finish extraction in reverse. Expect exactly two sources on the original path, the newer correction to win and no duplicate question. Repeat with an explicit new request and verify a fork at Q1 with Q2 intact.

## Interpreting successive captures

With no active problem, the first screenshot starts one immediately. Once a problem exists, only an explicit **New problem** starts another. A screenshot that looks unrelated could be a different section of the same task. Never infer a switch from its contents. Keep captures bound to their original context across a later switch.

Start interpretation and a provisional answer on the first screenshot. Stream the best available task and solution immediately, qualifying uncertain assumptions. Do not wait for complete extraction, another screenshot or a quiet period. Extract evidence once per distinct screenshot. Reconcile overlapping text, examples, constraints and code in capture order as evidence arrives. Feed updates to the capture strategy under test. Ignore duplicates. A new constraint can revise the current answer without adding a question. A changed request can introduce a follow-up.

Retain previous revisions for inspection through Sources. Show the corrected answer by default. Keep revisions out of the fork tree. For materially different plausible requests, publish the most likely answer first and preserve alternatives as conversation forks without asking for clarification. Compare starting alternatives immediately with deferring them until the primary answer is usable.

## Updating approaches with each screenshot

Start the base answer and applicable optimizations concurrently. Give the base answer priority for initial generation when capacity is limited. For each subsequent distinct screenshot, take the selected approach at capture time and send the same reconciled evidence to that level and all applicable higher levels for the same question and path. Give these updates equal priority, including work already in progress. Never wait for a lower level to finish before updating a higher one.

| Selected when captured | Revise together | Leave unchanged |
| --- | --- | --- |
| Naive | Naive, optimized, further optimized | Other questions and independent paths |
| Optimized | Optimized, further optimized | Naive and unrelated paths |
| Further optimized | Further optimized | Both lower levels and unrelated paths |

Use the evidence revision to reject late output separately for each approach. A slower approach can retain its previous answer while updating. Do not mark it current against evidence it has yet to process. Verify with two rapid corrections, a selection change between captures and reversed completion order. Revising an existing approach preserves its thread and the question's read state.

For a [follow-up](../landscape-reader/spec.md#analysis-and-follow-ups), start at the selected level and include any meaningful higher approach even if that thread does not yet exist. Use at most three levels. If only two distinct approaches exist, show two. Never invent an extra approach to fill a slot.

## What runs in parallel

The parts of a solution can be streamed and repaired separately. A single model request can produce several parts. Schedule independent work concurrently within available capacity, then start dependent work as its inputs arrive.

| Available input | Work that can start |
| --- | --- |
| First screenshot | Extract evidence and start the best provisional answer. Continue reconciling later evidence. |
| Tentative task and approach | Draft code, direct explanation and worked example alongside other approaches. Prioritize the selected language. |
| A code step with stable identifiers | Attach comments and Focus references. Check ranges when the step is complete. Translate the step to the other language when scheduled. |
| A worked trace | Derive the table or diagram. Check it once complete. |
| Assembled solution | Check syntax, walkthrough and complexity against the implementation. Repair failed parts independently where possible. |

Record start, first delta and finish times per approach and part. Verify that a slow diagram or optimization cannot block the first usable code. If code changes during a repair, invalidate checks tied to the old version.

## Validation and repair

Stream provisional text immediately. Check each part once enough of it has arrived to judge it. An unfinished function or diagram is expected while streaming. Keep the last usable version available on failure.

| What can go wrong | What to check | Smallest useful repair |
| --- | --- | --- |
| Focus highlights a missing line | Resolve step IDs and check line ranges against the matching solution version | Correct the highlight metadata |
| A diagram cannot render | Parse the completed Mermaid block | Repair that block and retain its text description |
| Python has invalid syntax | Parse the assembled Python without running it | Repair the faulty code and recheck affected step references |
| A worked example shows one path while the task asks for all paths | Compare the trace and answer with known expected results where available | Correct the example if only the example is wrong. If the algorithm is wrong, revise the solution and recheck dependent content |

The [current reader parser](../../../frontend/mla-tamagui/features/reader/domain/response.ts) already checks structural references. These checks cannot prove correctness or complexity. Distinguish a failed check from an unknown result. Do not execute arbitrary captured code. For benchmarks use known examples with independently established expected answers.

Prefer deterministic fixes when unambiguous. Otherwise provide the failing part, diagnostic and relevant context to a repair request. Allow one automatic repair attempt per failed part per evidence revision. Preserve usable content and offer manual retry if it fails. New evidence permits a fresh attempt. A repaired algorithm can invalidate pseudocode, Focus, examples, explanation and costs. Recheck those dependencies and replace only stale parts. A newer capture supersedes an older repair.

## Model selection and performance

Use existing RCA routing with separate preferences for interpretation, generation, explanation, translation and repair. Compare a single multimodal request streaming directly from the first screenshot with separate interpretation and generation requests that overlap on early evidence. Hold capture strategy constant for that comparison, then hold the chosen request pattern constant for the capture experiment. Record model, load, cost and correctness for each run.

Measure median and p95 on the phone for each milestone in a separate hardware check. These targets do not gate capture integration. Start the clock at submission, including upload. For cached adjustments start at the tap. Report sample sizes and cold versus warm runs separately. Use single runs for exploration only.

| Milestone | Target |
| --- | ---: |
| Capture acknowledged | 200 ms |
| First inferred problem text visible | 1.5 s |
| First solution content visible | 3 s |
| First readable code | 5 s |
| Base answer complete | 15 s |
| First applicable optimization available | 25 s |
| Cached presentation change visible | 50 ms |

## Experiment before choosing a capture strategy

Run both variants behind the same reader and chat contract. Keep evidence, model, concurrency budget and presentation identical. Avoid a waiting period before starting work.

| Variant | While an answer is in progress | After completion |
| --- | --- | --- |
| A. Steer | Send reconciled updates to the running turn. Update the same visible entry in place. | Start a new entry using the accumulated context. |
| B. Independent answers | Start a worker per distinct capture. Give it all evidence through that capture and the preceding worker's available context. Let each finish independently. | Continue the same stacking behavior. |

For B, when the second screenshot arrives, give B both screenshots and a snapshot of A's progress so far. Include available extracted facts, assumptions, partial answer and code with their sources. Never wait for A to finish. C inherits the accumulated context the same way. Treat provisional output as revisable and let newer evidence override it. Test that B can correct A and that A finishing last cannot undo B's correction.

For A, close the steering window when the base solution, explanation and complexity analysis are complete. Outstanding optimizations do not delay this boundary. In both variants, additional evidence for the same question produces answer revisions accessible through Sources. Only a distinct follow-up advances the question counter or earns an unread badge.

## Progressive delivery for the MVP

The [Figma prototype](https://www.figma.com/proto/mCQnyUa9Fg0embQ1H1ls49/Code-in-landscape-%C2%B7-Mobile-learning?page-id=26%3A825&node-id=29-13788&starting-point-node-id=404%3A24950&scaling=scale-down&hide-ui=1) demonstrates prepared states. Use them as acceptance examples for the RCA stream. Measure actual latency on live runs.

| Observed interaction | What both clients need from RCA |
| --- | --- |
| New problem shows the Word Ladder II task with an empty code pane | Inferred title and task available independently of solution output |
| The first answer stays visible at 1/2 then 1/3 as unread grows from one to two | Separate question arrivals from selected position and read state |
| History opens “Store parents instead of copying paths” at 1/1 | Parent question, alternative approach, branch point and path-specific history |
| Sources shows the statement, start, end and word list beside the optimized code | Answer-scoped excerpts linked to original captures |
| Focus narrows the code while the diagram stays in place | Shared step identifiers, relevant code ranges and example data independent of layout |

Stream independently parseable parts as soon as usable. Accept code first or explanation first. Prioritize the selected language. Compare concurrent and deferred generation of the second language. Include annotations for local density and length changes, emphasis and Focus so cached answers work offline without inference.

Keep the latest available revision separate from the revision a client is reading. A client can update an untouched answer in place or keep the current revision and reading anchor after interaction. Expose which revision supersedes which and allow fetching either. The visual indication remains open.

### Stream contract

Use the authenticated RCA WebSocket for both clients. The [thread API](../../../libraries/agent-api/agent-api-agent/src/lib.rs) already provides subscription and replay by thread. The [OpenCode adapter](../../../backend/remote-chat-agent/cli-driver/src/domain/opencode.rs) receives incremental text. The reader currently waits for the final `runs.ask` result. Add problem operations for create, capture, get, subscribe, fork and retry. Problem subscriptions must include child threads.

Forward text as it arrives, including the first few characters of a task, code block, direct answer, example, takeaway, walkthrough or complexity analysis. Each frame must be parseable independently even while the content is incomplete. Never buffer a whole answer, function or JSON document before displaying its first text. Keep generation internals out of the stream.

Use Markdown text, tables and fenced Mermaid diagrams for worked examples. Stream the source incrementally. Clients can display ordinary text immediately and render diagrams once valid. Provide a short text description that still makes sense if a diagram fails. Keep solution language, step identifiers, focus ranges and source references as structured metadata.

### Implementation defaults

- Address each part by thread, question, approach, answer revision, part key and generation attempt. Send append operations with offsets, explicit replacements for corrections and a completion or failure signal. Keep solution version and evidence references attached to the revision. Ignore stale attempts. Preserve successful parts when retrying failed or missing ones.
- Use a problem snapshot including active partial text and a cursor for each thread. Reuse `thread.subscribe` with `after_seq` internally. Refresh membership when a fork appears or the client reconnects. Subscribe from the snapshot cursors so a change during loading cannot disappear. Fall back to a fresh snapshot on a gap. Test a new child appearing during reconnect.
- Store one shared read marker per learner and question, independent of approach. Keep reading position, displayed revision and preferences on each device.
- Signal base completion independently of optimization work. Measure time to first painted character separately from time to first useful and first correct answer. Pause the producer mid-sentence and mid-function and verify both clients display the prefix before resuming. Disconnect during a partial Mermaid block, replay a duplicate and verify identical final output with no repeated text.

## Capture experiment verification

RCA's [running turn](../../../backend/remote-chat-agent/group-agent/src/application/runner.rs) accepts a steering prompt. [OpenCode](../../../backend/remote-chat-agent/cli-driver/src/infrastructure/opencode_sessions.rs) sends it to the live session. Verify when the result first incorporates the update. A successful send alone cannot establish that. For B, start independent work without waiting for a completed parent turn. Keep each result tied to its evidence so an older completion cannot replace a newer correction.

### Paired replay

1. Replay a synthetic statement, overlapping example and final constraint that invalidates the first approach. Include a duplicate. Repeat with the constraint just before and just after completion, with extraction finishing out of order and with a genuine follow-up. Use a single capture as a control.
2. Record client timestamps for first readable content from the first capture and first correct answer incorporating all evidence from the final capture. Include the time spent displaying contradicted content, visible rewrites, loss of reading position, new entries, unread count, model calls and cost. Verify correctness against known inputs and expected results.
3. Use controlled timing for route tests and paired live RCA runs for latency. Alternate run order. Record the landscape iPhone 14 Pro simulator and compare both variants side by side. Hold alternative interpretation scheduling constant, then compare scheduling separately on ambiguous inputs.
4. Reject any variant that loses evidence, allows a late answer to win or leaks context across paths. Compare time to useful content and time to the corrected answer alongside reading disruption. Report both if they favor different variants. No winner has been selected.

## Current integration and first proof

The [reader adapter](../../../frontend/mla-tamagui/features/reader/data/rca.ts) sends individual model requests. The [journal](../../../frontend/mla-tamagui/features/reader/state/useJournal.ts) coordinates generation and the [chat bridge](../../../frontend/libraries/app-platform/src/adapters/readerDiscussion.ts) tracks replies in memory.

Start with one synthetic capture and one chat follow-up. Close the submitting client before completion. Reopen chat and restore the reader without its local cache. Compare question identity, source references, code, worked example and complexity in both surfaces. Verify that reopening adds no generation requests and replay creates no duplicate answers.

## Automated capture verification

Use the [shared device input contract](../../adr/0009-supply-test-inputs-at-the-device-boundary.md) in explicitly enabled device lab builds, including CI. The reader, RCA chat, terminal attachments and LeetCode voice editing share the relevant input adapters. A separate library accepts existing files, generates and caches fixtures, and uploads them to a standalone service. The harness only operates the device.

First complete and record the full reader journey on the iOS simulator. Then repeat the same Lua scenario with identical inputs in the browser. Both must exercise real RCA pairing, authenticated connection, local storage, upload, disconnect and restore. Compare transcripts, evidence and conversation paths across runs. Keep capture logic shared and adapt device access per platform. Attempt the Android emulator only if time remains after both pass. Android does not gate this issue.

Run fixture generation, delivery, isolation and failure checks in CI on relevant changes. Separately verify real RCA transcription, image interpretation and generation. Automatic pairing with the fixture service only supplies device inputs.

Start a recording, cancel it and confirm the next recording uses the next clip. Stop recording after playback completion. Interrupt the audio upload and verify the retry reuses the saved clip. After transcription, lose the capture receipt and verify the retry reuses the saved transcript and capture ID. Neither retry consumes another fixture. Wait for observed events with bounded timeouts. Avoid arbitrary sleeps. Report consumption timestamps and unused fixtures.

Use the fixture library's CLI or Lua namespace to replace a single input or supply an ordered queue. Check which inputs the app consumed and when. Verify session isolation and automatic cleanup. An unexpected input request must fail with a diagnostic and leave the real device untouched. Separately exercise permission denial, cancellation, unavailable hardware, an empty recording, corrupt media and configurable delays through the normal app interfaces.

Cover microphone audio, camera stills and video, ordered photo selections, clipboard text and images, and desktop screenshots. Supply a screenshot fixture at the desktop input boundary and use the normal sender. The reader's camera action captures a still image. Video is a capability of the shared library.

Exercise the reader's actual controls with a known problem image and a spoken question about the selected solution. Verify the image is interpreted, the audio is transcribed, and the submission reaches RCA on the intended path. Disconnect after acknowledgement and reopen the reader and chat. Check that the transcript and answer each appear once, with the original evidence. An existing recording of direct submission to the speech endpoint covers only the service portion.

Record device input fixtures as part of the test conditions. Publish the recording and results. Separately verify microphone and camera quality, OS permission prompts and [on-device timing](#model-selection-and-performance) on hardware. These checks do not block issue 139.

## Delivery milestones

| Order | Depends on | Deliver and verify |
| --- | --- | --- |
| 1. First visible answer | Existing RCA socket and model routing | Run the synthetic capture and chat proof above. Verify first text appears before completion in both clients. Measure first paint from submission. |
| 2. Streaming and recovery | 1 | Add structured parts, snapshots, replay, validation and one repair attempt. Inject an interrupted diagram and malformed Focus reference. Recover without duplicate text or regenerating working parts. Verify the deadline with a controlled clock. |
| 3. Persistent conversations | 2 | Add nested threads, readable Sources, shared question read status and independent resume. Replay the Word Ladder II sequence and verify archival, permanent deletion and late completions. |
| 4. Capture routing | 3 | Connect desktop screenshots, dictation and chat. Pass the automated reader capture, offline, duplicate and older-question cases above. Verify navigation never cancels generation. |
| 5. Generation experiments | 2 for initial tests, 4 for end-to-end comparison | Compare model routing, combined versus overlapping requests, steering versus independent answers and secondary language scheduling separately. Verify equal updates from the selected level upwards. Record latency, quality, cost and the chosen defaults. |
| 6. Release evidence | 1–5 | Run mounted reader flows, live RCA integration and the landscape iPhone 14 Pro simulator walkthrough. Include the automated reader capture proof. Publish the report, recordings and route-specific EAS Update. Keep visual approval under issue 138 separate. |

## Reader execution deadline

RCA starts a single 30-second budget when it accepts a capture revision. The [phone latency targets](#model-selection-and-performance) include upload time and measure what the learner sees. Keep unrelated RCA workloads unchanged.

- At five seconds after RCA accepts the capture, if no usable solution text or code has arrived, try one alternate model for the base answer. A title, acknowledgement or heartbeat does not count. Keep the first useful result and discard late competing output. Skip fallback if no alternative is available.
- At thirty seconds from acceptance, stop unfinished work for that capture revision on the service, including optional optimizations and repairs. Preserve completed parts and the last usable answer. Mark missing parts retryable. Fallback, partial output, repairs and reconnects all share the original deadline.
- Offline queue time does not consume the server budget. Report upload and queue delays separately. A genuinely new capture gets its own budget. A duplicate cannot extend one.

### Acceptance checks with a controlled clock

| Given | When | Then |
| --- | --- | --- |
| Silence or only a title, acknowledgement or heartbeat | The clock reaches 5 s | Start one available fallback alongside the primary. Keep the original deadline. |
| A useful explanation at 4 s with code still pending | The clock reaches 5 s | Continue the primary alone. |
| Two competing attempts | Either produces useful solution content first | Stream only that winner’s solution. Never interleave the competing answer. |
| A completed base and an optimization at 25 s | A diagram repair is still running at 30 s | Stop unfinished work, retain both answers and allow retry of the diagram. |
| A reconnect or duplicate submission at 29 s | A late result arrives after 30 s | Reject the expired result. Verify no work remains for that revision and unrelated requests continue. |
