# C3 · Reconcile follow-ups in Reader and reopened chat

[Local results and original inputs](local.json) · [Hosted results and original inputs](hosted.json) · [Executable comparisons](reconciliation.test.mts)

These are service replays through the public desktop socket with live inference and a landscape iPhone 15 Pro web device. The installed shortcut is covered in [C2](../installed/README.md). C3 uses authored controls so a change of one character, delivery order or representation can be isolated.

| Scenario | Local recording | Hosted recording | Result |
| --- | --- | --- | --- |
| Route notice, AX | [Reader](local-root.mp4) | [Reader](hosted-root.mp4) | One capture. Fares missing. |
| Same notice, screenshot | [Reader](local-repeat.mp4) | [Reader](hosted-repeat.mp4) | Original receipt, unchanged snapshot and zero stream events. The hosted comparison took 1,661 ms. |
| Add a diagram, hybrid | [Reader](local-diagram.mp4) | [Reader](hosted-diagram.mp4) | One revision. A → C → D costs €11. B is closed. |
| Ask about reopening B | [Reader](local-second.mp4) | [Reader](hosted-second.mp4) | Same thread. A → B → D costs €5. The reader stays on question one. |
| Ask about doubling A–C from question one | [Arrival](local-branch.mp4) · [fork and Sources](local-fork.mp4) | [Arrival](hosted-branch.mp4) · [both answers and Sources](hosted-fork.mp4) | Separate thread, €18. Two captures and the chat question. |
| Reopen the fork in regular chat | [Chat](local-chat.mp4) | [Chat](hosted-chat.mp4) | The same €18 answer under “Fork from Q1”. Clips begin after pairing. |
| Earlier press delivered last, AX | [Reader](local-order.mp4) · [Sources](local-ordered-sources.mp4) | [Reader](hosted-order.mp4) · [Sources](hosted-ordered-sources.mp4) | Three inputs in press order. Seven passes the corrected inclusive threshold. Exact repeat adds zero. |
| Stable editor, hybrid | [Reader](local-stable.mp4) | [Reader](hosted-stable.mp4) | Both inputs say `n <= 7`. |
| Deliberate disagreement, hybrid | [Reader](local-conflict.mp4) | [Reader](hosted-conflict.mp4) | AX says `n < 7`. Both answers qualify the conflict and use the visible `n <= 7`. |
| Different-looking view after switching selection | [Reader](local-destination.mp4) | [Reader](hosted-destination.mp4) | Capture destination was the route. Switching to the separate threshold problem before submitting the sensor note left that selection intact. The note revised the route. |

## Reproduce

1. Use the same model configuration as [C1](../contract/README.md). Pair separate sender and observer devices to one RCA and open its library in Reader. For each new replay use unique IDs, with the same substitutions in parent references. Send each `runs.*.input` to `problem.capture`. Replace a source's `file` and `sha256` fields with `image`, the file encoded as a PNG data URL. Do not send the surrounding report or expected answers.
2. Submit root, repeat, diagram, second and branch in order. Observe `problem.subscribe`, confirm receipts with `problem.get` and let pending answers settle. Visit the second question, expand its parent under History, open the follow-up, inspect Sources and reopen through Chat. Compare assistant text from the saved answer, `thread.history` reader turns and the T3 bounded chat projection. The SHA-256 digests in both reports cover the entire strings. Compare the prefix before adding the later sensor note. The Reader panel displays the original image with its AX text. Chat identifies the capture and includes AX text.
3. For the threshold case send `pressOrder.submissions` in array order. Submit the newer correction while the initial answer is working, then deliver the earlier press, then send the repeat after settlement. The last delivery owns the merged revision ID. Within that revision, the later press is last in the evidence and determines the answer. The separate stable and conflict cases use the same [visible editor](threshold.png). For the destination case, read `problem.destination` on the diagram, select the stable threshold, then submit the recorded input with its original parent.
4. Run `node --test docs/plans/rca-reader/captures/reconciliation/reconciliation.test.mts` for offline verification. Each report indexes the published harness run IDs. Receipt times exclude acquisition. Total time includes waiting for higher levels. All 55 harness reports were published.

## Defects retained in the record

- On the [earlier hosted build](hosted-before.mp4), an equivalent image caused three extra answers. The [notice](notice.png) and its AX text now resolve to one answer. A repeated submission retained its receipt across a local service restart.
- The [first local run](local-cold.mp4) hit the 30-second generation limit. Its routing call then failed while the executor was starting. The warm comparison started after the executor processed session cleanup. The failed counts and recordings remain separate.
- A [late edit](local-misrouted.mp4) initially became a separate question. Comparing the adjacent observations on both sides of a late press kept the correction in one question.
- A [direct question](local-misclassified.mp4) sometimes revised the map. A single-line chat question ending in a question mark now goes directly to the existing turn and fork logic. Other inputs still use the classifier when needed.
- Four local harness reports failed. The first assumed an empty library. Another expected a remote selection to move a reader who was already reading. One scrolled past a collapsed parent. One relaunched without the clipboard fixture session. The subsequent recordings use a populated library, local navigation, explicit parent expansion and a paired fixture launch.
- One secondary approach for the reopening question failed on each target. All primary comparison answers completed. The hosted fork repeated its question in the explanation. Keep both issues for quality work.
- The local controls were collected during development. The operator replay used the adjacent-edit fix, and the final routing sequence used the direct-question fix. The complete hosted series ran at `2470d79a1` with a separate executor at `31d491b8c`. Both the Mac and another private network node reported the deployed revision. The upgrade preserved all 55 earlier answers and the selection.
