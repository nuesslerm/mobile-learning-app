# Browser captures through CMLA

Design interview in progress. This records the agreed scope and the questions that still affect how the tests should work.

## What the learner needs

I want to press a shortcut while reading a problem in one browser window and see a useful answer in Reader immediately. When I scroll, edit code or reveal a failing test, I want RCA to understand what changed and keep the discussion on the right path.

The [previous journey](../device-inputs/web-journey.md) verified delivery and conversation history with synthetic image files. It left two questions open. Can RCA interpret a real, cluttered browser view? Can the installed CMLA capture and deliver that view through its ordinary shortcut?

## Agreed scope

1. Capture real browser views and replay the sequences through RCA. Preserve permitted inputs, their order and the expected facts for each step. Use one browser window per sequence. Exclude stitching across windows.
2. Compare accessibility text (AX) and actual screenshots from equivalent browser states. CMLA should send either representation without running local OCR. Prefer AX when outcomes are comparable. Measure the effect on answer quality and responsiveness before choosing a default.
3. Use the installed macOS CMLA shortcut, real RCA inference and landscape Reader on the iPhone simulator. Repeat with the web Reader. Record the desktop and Reader so each trigger can be followed to the displayed result. A file replay alone cannot verify the shortcut.
4. Isolate losses during capture, delivery, interpretation, routing, generation and display. Refine CMLA, RCA, model selection and prompts where the evidence warrants a change. Repeat the same cases and keep before and after results.

### Example material

- LeetCode pages covering arrays, strings, graph or tree diagrams, dynamic programming, mathematical notation, long statements and partial solutions.
- Less structured notes in Google Docs and longer competitive programming tasks.
- A browser IDE with realistic 30–60 minute tasks, such as implementing a circuit breaker, writing tests or debugging an existing implementation.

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

## Gaps in the current path

At [the inspected revision](https://github.com/nuesslerm/mobile-learning-app/commit/95c59a21da1d5304e74e3d3c40986e928dce9cfc), [CMLA](../../../clis/cmla/Sources/CMLA/AppDelegate.swift) requests screen access at launch and checks it on every capture. Its AX option adds text after full-display capture and local OCR. The [AX extractor](../../../clis/cmla/Sources/CMLA/AXTextExtractor.swift) can fall back from the focused window to the application. The [upload](../../../clis/cmla/Sources/CMLA/IngestClient.swift) contains text and metadata, with no image.

The [RCA desktop sender](../../../clis/rca/src/infrastructure/capture.rs) already queues images and retains their destinations. It submits a capture with a parent as a revision. The [request versus evidence decision](../../../backend/remote-chat-agent/service-core/src/application/agent_groups/problems/turns.rs) runs for a continuation with a parent. Test an explicit new question on the desktop path to expose the difference.

## Open decisions

- What can the shortcut read from the active page, and what should it do if AX is incomplete?
- How does the learner request a screenshot or explicitly start a new problem?
- How should the test score offscreen information, partial code, later edits and unexpected delay?
- What should Reader show as the original source for a text capture?
