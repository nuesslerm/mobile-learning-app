# Browser captures through CMLA

RCA must support AX text, a screenshot or both in one capture. The production default is undecided. Choose it only after comparing all three modes. The historical timings below describe the existing app. The benchmark and end-to-end checks are planned.

## What the learner needs

I want to press a shortcut while reading a problem in one browser window and see a useful answer in Reader immediately. When I scroll, edit code or reveal a failing test, I want RCA to understand what changed and keep the discussion on the right path.

The [previous journey](../device-inputs/web-journey.md) verified delivery and conversation history with synthetic image files. It left two questions open. Can RCA interpret a real, cluttered browser view? Can the installed CMLA capture and deliver that view through its ordinary shortcut?

## Implementation and verification order

1. Capture real browser views. Commit reproducible inputs where permitted, their order and the expected facts for each step. Use one browser window per sequence. Exclude stitching across windows.
2. Make all three modes independently selectable. For hybrid, CMLA reads macOS accessibility text (AX) and captures the window image in parallel. RCA accepts the pair in one request. Verify the [input contract](#rca-input-contract) before comparing outcomes.
3. Replay the six-case pilot, then the [expanded comparison](#browser-and-reader-coverage). Explicitly select each mode for the same starting views and follow-ups. Record the results before recommending a default.
4. Use the installed macOS CMLA shortcut, real RCA inference and landscape Reader on the iPhone simulator. Repeat with the web Reader. Record the desktop and Reader so each trigger can be followed to the displayed result. A file replay alone cannot verify the shortcut.
5. Isolate losses during capture, delivery, interpretation, routing, generation and display. Refine CMLA, RCA, model selection and prompts where the evidence warrants a change. Replay the same cases across all modes, retain before and after results and confirm the default against the final comparison.

### RCA input contract

| Mode selected | CMLA sends | RCA must demonstrate |
| --- | --- | --- |
| AX only | Structured accessibility text | Answer from text without requiring an image. |
| Screenshot only | Original window image | Answer from the image without requiring AX or local OCR. |
| Hybrid | Both inputs from one press | Combine complementary evidence, reconcile overlap and produce one capture receipt and one source entry. |

Use a case where only AX exposes an offscreen constraint and only the screenshot explains a diagram. Verify that RCA uses both facts in the same answer, preserves both originals and handles a repeated submission without starting another answer. Keep this check even if a single-input mode wins the benchmark.

### Shortcut behavior

The [active window](../../../GLOSSARY.md#problems-and-conversations) is the app window the learner is using when the shortcut fires. The active capture context is the destination in RCA. Changing windows alone cannot change that destination.

| Action | Initial shortcut | Behavior |
| --- | --- | --- |
| Configured capture | ⌃⌥⌘S | Use the selected browser mode. For other apps take an image of the active window. |
| Screenshot only | ⌃⌥⌘D | Take an image of the active window directly. Skip text extraction. |
| AX only | ⌃⌥⌘A | Read the active document or window in any app that exposes useful accessibility content. Never take a screenshot in this mode. |
| New problem and capture | ⌃⌥⌘N | Start a separate problem explicitly using the same mode as ⌃⌥⌘S. |

Make all four actions available through ordinary shortcut configuration. Allow learners to select any of the three modes for ⌃⌥⌘S regardless of which one becomes the default. The choice of capture mode is independent of the destination. CMLA does no OCR.

CMLA runs in the background. Each capture requires a shortcut. No CMLA menus, windows, notifications, toasts, progress indicators or clipboard changes during use. Preserve typing, app focus, selection, cursor and scroll position. Leave macOS privacy controls and indicators intact. Separate permission setup from capture. Never broaden a failed window lookup to the whole app or display.

### Delivery and failures

CMLA handles pairing, capture, destination selection and submission. Each press starts a fresh capture immediately, even during another upload or answer. Bind the source, destination and sequence at the press. Upload and process concurrently. RCA uses the press order to reconcile updates even when a later capture finishes first.

For hybrid, start both reads together. Submit once as soon as both finish. If one fails, use the other as soon as it is ready. At the measured deadline, send any usable result from the intended source and ignore late completions. Never send a second request for that press. Drop a capture if neither input is usable. A missing sequence must never block later submissions.

Verify the active window and document still match before combining inputs. If the user switches tabs or windows during acquisition and the inputs cannot be attributed to the same original document, discard the attempt. Never activate a window, change tabs or take a replacement capture. A content edit within the same document is a separate case handled by RCA.

Production capture and submission failures are silent. The learner can retry by pressing the shortcut again. CMLA keeps no persistent queue, schedules no automatic retry and can lose unsent work on exit. Development builds may record timings and failure reasons without captured content or visible indicators. Keep OS permission controls intact.

Once RCA accepts a capture, its normal durable receipt, saved conversation and streaming behavior apply. Reader shows the inferred task and answer as they become available. The [existing offline sender](spec.md#offline-capture) retains its own queue. That queue is outside the CMLA path.

### What CMLA sends

Use read-only macOS `AXUIElement` inspection. CMLA performs no browser automation, script injection, Playwright or Chrome DevTools Protocol calls. Separate the test harness that operates Reader from CMLA's acquisition path. Scope AX to the active document in a browser and the active window in another app. Exclude other tabs, browser navigation controls, unrelated windows and other apps. Preserve headings, paragraphs, code indentation and repeated lines, file names, tables, selections, editor contents, terminal output and test failures where exposed. CMLA does no inference or task-specific interpretation.

Send the complete state for each capture within the chosen scope. A hybrid submission has one capture ID, sequence, timestamp and destination covering both inputs. Neither input starts its own turn. RCA reconciles facts within the capture, compares successive captures and identifies the current implementation. Preserve small meaningful differences such as a changed comparison operator. Distinguish deleted code from code scrolled out of view when the evidence permits it.

### When text and image disagree

The two reads are independent. [Chromium's accessibility cache](https://chromium.googlesource.com/chromium/src/%2B/main/docs/accessibility/overview.md) can briefly lag the rendered page. A test result can also change while CMLA reads the document. Prefer the screenshot for visible state and spatial relationships. Use AX for exact text and additional context when consistent with that state. If a disagreement changes the solution and cannot be resolved, qualify the assumption in the answer.

Test a controlled editor with a changed comparison operator and a test panel that updates during capture. Include a stable view as a control. Record natural disagreements separately from intentionally mismatched fixtures. Report occurrences over paired captures by browser. Offscreen facts found only in AX are additional evidence.

### Sources and counting

Reader and saved chat keep the original structured AX text or image available in Sources. Group both originals under the same hybrid capture. Count a follow-up once if it contributes new evidence to the path. Keep the count separate from unread answers.

| Sequence on the same question | Added to follow-up count | Result |
| --- | ---: | --- |
| AX provides the initial statement | 0 | Begin the answer. |
| A screenshot repeats the statement | 0 | Keep the answer. Skip duplicate generation. |
| A hybrid capture adds a diagram and a constraint | 1 | Revise the answer using both facts. |
| A later capture changes only an input limit | 1 | Reconsider affected approaches on the same question. |

### Benchmark material

Start with one case in each category. Verify the method on those six, then expand to 30 total.

| Category | Total | Coverage |
| --- | ---: | --- |
| LeetCode | 8 | Arrays, strings, diagrams, dynamic programming, notation, long statements and partial solutions |
| Competitive programming | 5 | Longer tasks, multiple examples and input limits |
| Google Docs | 5 | Loosely structured notes, edits and scattered requirements |
| Browser IDE implementation | 4 | Features such as a circuit breaker |
| Browser IDE debugging | 4 | Existing code and failures |
| Browser IDE test writing | 4 | Missing coverage and edge cases |

Use realistic 30–60 minute IDE tasks. Limit browser coverage to Chrome and Firefox. Run each mode in a fresh conversation with the same starting state and follow-up sequence. Keep the RCA model, prompt and settings fixed for the initial comparison. Log any unavoidable differences.

### Browser and Reader coverage

| Stage | Chrome source | Firefox source |
| --- | ---: | ---: |
| Pilot all three modes | 6 cases | 6 cases |
| Expanded comparison | 30 cases | 6 representative cases |
| Installed CMLA → RCA → landscape iPhone simulator | 6 sequences | 6 sequences |
| Installed CMLA → RCA → web Reader | 6 sequences | 6 sequences |

Use the six pilot cases as the common subset, one per category. Expand Firefox coverage where results diverge materially. In each installed-app sequence, trigger the real shortcut, capture a follow-up in the same window and verify the resulting evidence, answer and history. Repeat on the web Reader after the simulator. Keep both recordings linked to the capture sequence.

### Comparing hybrid, AX only and screenshot only

| Comparison | How to run it | What it tells us |
| --- | --- | --- |
| Equivalent information | Use matched views where the same task facts are available in all three modes. Restrict AX to visible content here. Verify the facts before scoring. | How well RCA interprets each representation and what the extra input costs. |
| Real use | Repeat the same interactions with each mode at its natural scope. Allow whole-document AX when available. Record which facts each step actually exposes. | How many presses and how much time it takes to reach a correct answer, including any benefit or distraction from offscreen text. |

Keep cases with genuinely missing information in the real-use results. For example, an image-only diagram can be absent from AX. A later scroll can expose a constraint that AX already supplied. Neither case establishes interpretation quality under equal inputs.

Rank the modes per category by correctness, then time from the first press to a useful correct answer and the number of captures needed to reach it. Report completion time and inference cost as secondary measures. Include failed cases and cases still unsolved at the end of the sequence. Show where hybrid fixes an error, adds a new error or adds latency or cost for the same result. Use the real-use results to recommend the default. Leave the choice open if the evidence is inconclusive.

Measure from the shortcut press. Record AX and image start and finish independently, time until the request is ready, payload size, RCA receipt, first painted content, first useful output, first correct useful output and completion. Record model input usage and inference cost. For hybrid measure elapsed time across both overlapping operations. Report failed and partial attempts so losing one input cannot make hybrid appear faster.

### Choosing the hybrid deadline

Compare a short wait with a budget of about one second from the press. Return immediately when both inputs are ready. For example, an image might be ready at 80 ms and AX might finish at 900 ms with constraints that would otherwise take two more captures to reveal. Count the time spent scrolling and capturing those extra views, including the resulting RCA work, from the first press until Reader displays a correct useful answer. Report the proportion solved with one press, the total number of presses and the time to that answer. Also measure the extra wait where AX adds nothing. Use these results to choose the deadline.

### Browser impact

Limit this assessment to ordinary webpages in Chrome and Firefox on macOS. On controlled pages, check for visible browser warnings, prompts and interaction changes. Record the browser and OS versions, permissions and whether a recording was active. A run without observable disruption establishes that result for the tested configuration only.

[Chromium can retain accessibility modes across calls](https://chromium.googlesource.com/chromium/src/%2B/HEAD/content/browser/accessibility/browser_accessibility_state_impl.cc#499). Measure the first AX request separately from subsequent requests. Compare CPU use and responsiveness during the same editing and scrolling workload before, during and after capture. Keep a separate baseline without CMLA reads. Capture the recording overhead consistently. Report observed effects independently for Chrome and Firefox on macOS.

### Expected behavior

Follow the [Reader capture rules](spec.md#interpreting-successive-captures). Start answering from the first view. Once a problem exists, only an explicit New problem action starts another.

| What the learner captures | What to check |
| --- | --- |
| Initial problem statement | Identify the task and begin a useful answer without waiting for another capture. |
| Scrolled examples | Integrate the examples with the original statement. |
| Newly visible constraints | Revise affected approaches on the same question. |
| Partially written code | Distinguish the learner’s implementation from the generated solution. |
| Failing test | Relate the failure to the captured code and diagnose it. |
| Identical view | Avoid duplicate generation. |
| Overlapping view | Preserve prior evidence and incorporate the new material once. |
| Explicit follow-up question | Answer in context, preserving later answers when branching from an earlier one. |

Define expected facts and executable checks before each run. Compare recognized examples and constraints, correctness, evidence retention, question and fork placement, time to the first useful answer and completion, and agreement between Reader and saved chat. Keep intermediate evidence from controlled test content so each discrepancy can be traced to its first occurrence.

### Answers for different tasks

Keep the existing Reader interaction model. RCA adapts the structured answer to the task. Reader and chat render the same saved result. Show additional optimization levels only when a distinct approach helps. Score the earliest useful output separately from the earliest correct useful output. A heading or restatement alone qualifies for neither. Validate completed solutions with executable tests wherever possible.

| Task | First useful output | What the completed answer needs |
| --- | --- | --- |
| LeetCode | Applicable approach or meaningful implementation | Approach, implementation, walkthrough and complexity |
| Competitive programming | Viable algorithm addressing relevant constraints | Implementation, examples, limits and complexity |
| Google Docs | Actionable requirement inferred from the notes | Inferred requirements, assumptions and proposed solution |
| Browser IDE implementation | Concrete design decision or implementation step | Design, steps, relevant files and code |
| Browser IDE debugging | Evidence-backed diagnosis or actionable investigation | Root cause, affected code, correction and verification |
| Browser IDE test writing | Relevant missing test case | Coverage gaps, cases, implementation and rationale |

## Gaps in the current path

At [the inspected revision](https://github.com/nuesslerm/mobile-learning-app/commit/95c59a21da1d5304e74e3d3c40986e928dce9cfc), [CMLA](../../../clis/cmla/Sources/CMLA/AppDelegate.swift) requests screen access at launch and checks it on every capture. Its AX option adds text after full-display capture and local OCR. The [AX extractor](../../../clis/cmla/Sources/CMLA/AXTextExtractor.swift) can fall back from the focused window to the application. The [upload](../../../clis/cmla/Sources/CMLA/IngestClient.swift) contains text and metadata, with no image.

The [timing log](../../../clis/cmla/Sources/CMLA/AppDelegate.swift#L13-L28) reviewed on 31 December 2026 contained 17 successful captures. The full-display image step took 46–191 ms, with a median of 85 ms. Local OCR took a further 150 ms at the median. No sample reported extracted AX lines. These historical timings describe the old sequential path only. The [AX traversal](../../../clis/cmla/Sources/CMLA/AXTextExtractor.swift#L56-L72) checks a 2.5 s deadline between nodes. The new window-only and parallel paths need independent measurements.

The [RCA desktop sender](../../../clis/rca/src/infrastructure/capture.rs) already queues images and retains their destinations. It submits a capture with a parent as a revision. The [request versus evidence decision](../../../backend/remote-chat-agent/service-core/src/application/agent_groups/problems/turns.rs) runs for a continuation with a parent. Test an explicit new question on the desktop path to expose the difference.

## Decisions that depend on measurements

Report the recommended default, the hybrid deadline and any browser-specific regressions after the comparison. Show which failures justify changes in CMLA, RCA, prompts or model selection. Replay the same sequences after each change and retain before and after results.
