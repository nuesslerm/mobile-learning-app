# Browser captures through CMLA

Design interview in progress. This records the agreed scope and the questions that still affect how the tests should work.

## What the learner needs

I want to press a shortcut while reading a problem in one browser window and see a useful answer in Reader immediately. When I scroll, edit code or reveal a failing test, I want RCA to understand what changed and keep the discussion on the right path.

The [previous journey](../device-inputs/web-journey.md) verified delivery and conversation history with synthetic image files. It left two questions open. Can RCA interpret a real, cluttered browser view? Can the installed CMLA capture and deliver that view through its ordinary shortcut?

## Agreed scope

1. Capture real browser views and replay the sequences through RCA. Preserve permitted inputs, their order and the expected facts for each step. Use one browser window per sequence. Exclude stitching across windows.
2. Compare macOS accessibility text (AX) and actual screenshots from equivalent browser states. Send one representation per capture. CMLA does no OCR. Prefer AX when outcomes are comparable. Use screenshots where AX loses material context or produces worse results.
3. Use the installed macOS CMLA shortcut, real RCA inference and landscape Reader on the iPhone simulator. Repeat with the web Reader. Record the desktop and Reader so each trigger can be followed to the displayed result. A file replay alone cannot verify the shortcut.
4. Isolate losses during capture, delivery, interpretation, routing, generation and display. Refine CMLA, RCA, model selection and prompts where the evidence warrants a change. Repeat the same cases and keep before and after results.

### Shortcut behavior

The [active window](../../../GLOSSARY.md#problems-and-conversations) is the app window the learner is using when the shortcut fires. The active capture context is the destination in RCA. Changing windows alone cannot change that destination.

| Action | Behavior |
| --- | --- |
| Automatic capture | For a browser, use native macOS AX when adequate. Fall back to an image of the same window if AX cannot supply enough context. For another app, take an image of its active window. |
| Always screenshot | Take an image of the active window directly, including in browsers. |
| New problem and capture | Start a separate problem explicitly. Keep this configurable action separate from the two ways to capture. |

CMLA runs in the background. Each capture requires a shortcut. No CMLA menus, windows, notifications, toasts, progress indicators or clipboard changes during use. Preserve typing, app focus, selection, cursor and scroll position. Leave macOS privacy controls and indicators intact. Separate permission setup from capture. Never broaden a failed window lookup to the whole app or display.

CMLA handles pairing, capture, destination selection, delivery and brief status reporting. RCA acknowledges durable receipt. Reader begins showing the inferred task and streaming answer as soon as each becomes available. A failure must be discoverable and recoverable without interrupting the active app.

### What CMLA sends

Use the operating system accessibility interfaces for the active browser document. Keep extraction read-only. Exclude other tabs, navigation controls, unrelated windows and other apps. Preserve headings, paragraphs, code indentation and repeated lines, file names, tables, selections, editor contents, terminal output and test failures where exposed. CMLA does no inference or task-specific interpretation.

Send the complete state for each capture within the chosen scope. RCA compares successive captures, reconciles overlapping evidence and identifies the current implementation. A learner deleting code and a learner scrolling code out of view must be distinguishable when the available evidence permits it.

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

Use realistic 30–60 minute IDE tasks. Compare visible AX text, the whole active document when available, and a window image. Record which facts each method actually exposed. Measure whether offscreen content improves results or adds noise. A later scroll can reveal facts that whole-document AX already supplied. Measure model input usage and latency directly for each representation.

Rank the methods independently in each category by correctness first, then time to first useful answer, completion time and inference cost, in that order. Use the results to recommend the default. Keep both representations available for independent testing and explicit use.

On controlled pages, check for visible browser warnings, prompts and interaction changes. Record the browser and OS versions, permissions and whether a recording was active. A run without observable disruption establishes that result for the tested configuration only.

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

Keep the existing Reader interaction model. RCA adapts the structured answer to the task. Reader and chat render the same saved result. Show additional optimization levels only when a distinct approach helps.

| Task | What the answer needs |
| --- | --- |
| Algorithm | Approach, implementation, walkthrough and complexity |
| Feature | Design, implementation steps, relevant files and code |
| Debugging | Root cause, affected code, correction and verification |
| Test writing | Coverage gaps, cases, implementation and rationale |
| Unstructured notes | Inferred requirements, assumptions and proposed solution |

## Gaps in the current path

At [the inspected revision](https://github.com/nuesslerm/mobile-learning-app/commit/95c59a21da1d5304e74e3d3c40986e928dce9cfc), [CMLA](../../../clis/cmla/Sources/CMLA/AppDelegate.swift) requests screen access at launch and checks it on every capture. Its AX option adds text after full-display capture and local OCR. The [AX extractor](../../../clis/cmla/Sources/CMLA/AXTextExtractor.swift) can fall back from the focused window to the application. The [upload](../../../clis/cmla/Sources/CMLA/IngestClient.swift) contains text and metadata, with no image.

The [RCA desktop sender](../../../clis/rca/src/infrastructure/capture.rs) already queues images and retains their destinations. It submits a capture with a parent as a revision. The [request versus evidence decision](../../../backend/remote-chat-agent/service-core/src/application/agent_groups/problems/turns.rs) runs for a continuation with a parent. Test an explicit new question on the desktop path to expose the difference.

## Open decisions

- What signals should cause immediate screenshot fallback? What if RCA discovers a gap after delivery?
- Where should setup, failure information and retries live? How should rapid key presses and tab changes be handled?
- What should Reader show as the original source for text? How should it count overlapping or cross-format captures?
- Which browser and app combinations must pass, and what should count as a useful partial answer for each task?
