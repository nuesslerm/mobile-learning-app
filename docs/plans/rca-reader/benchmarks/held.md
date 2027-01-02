# Independent Reader verification

[Desktop](held-desktop.mp4) · [Phone](held-phone.mp4) · [Per-step observations](held.json) · [Frozen choices](finalist.md)

The frozen Sonnet assignment improved executable correctness on two distinct problems. It failed one required beginner review. The incumbent never finished either initial answer, so a comparison of matched completion medians is impossible. Retain the incumbent under the decision rule. No task was retried.

|Private comparison|Incumbent|Sonnet medium|Independent visual review|
|---|---|---|---|
|[Nesting](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=aff854dd4f9aaddb109d2347d4d023c4a0321d52cfe6058bdef571448f9f022c&beside=26dca3f0ed0b2741476f391c000331e1a1f20eeed960e65496c8bb9c9004783a)|No text in 30 s|4/4 checks, 9.28 s|Sonnet showed depth peaking at two and both invalidity checks.|
|[Add a limit](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=dec2181db67be5112be53e2e18804e32b116f387c63c0e557ec57b4efd31fa13&beside=f7d0aa6b23b50ba5d11ea0d1390f5674a5a7d59cd2a8b3d9ac5cdb56509dfb79)|8/8 checks, 28.96 s|8/8 checks, 7.29 s|Incumbent example contradicted both programs. Sonnet passed with one visible formatting defect.|
|[Circular fuel](https://ch-hg4fr66cj4.taila61461.ts.net:8898/rca.html?call=26d5fe06548382e15fe1fba4cba00efaa1231f9c155357ba534b6db657116578&beside=58cf889c25297ca9c6d013ffc8c37bdb944fd133013c787843ebe96c7dafe8a8)|No text in 30 s|4/4 checks, 8.23 s|Sonnet omitted the final stop and the reason a failed stretch can be skipped.|

## Diagnosis

Both MiniMax models accepted the initial prompts. Flash showed activity at 4.27 s and 1.67 s. The second request also saw M3 activity at 7.26 s. Neither produced answer text before the deployed deadline. Both requests contained the relevant task, constraints and screenshot. Provider progress alone never counts as a visible answer. The internal cause of the delay is unknown.

The follow-up used the original parent on each side. The deployed router finished at 3.17 s. Flash won, M3 was cancelled and two background optimization levels expired. The selected answer finished before the background jobs. The existing limit-free behavior and four new checks all passed. Both implementations returned −1 on the illustrated unbalanced trace with limit two. The deployed example incorrectly said three. Sonnet changed the signature and guarded the depth increment while preserving the original scan, equality and invalid-input handling. Its second trace leaked a text formatting command. Keep the original frame and verdict.

For the depot example, executing the displayed program starts at index one. Visiting indices 1, 2 and 0 leaves 0, 2 and 1 units. The last balance is missing. Starting later in the failed stretch removes a nonnegative prefix, leaving no more fuel at the failure. This reason was absent in the generated answer. The source was complete and the rendered explanation agreed with the raw version. Exclude both exposed families from any new confirmation.

## Reproduction and limits

Both sides ran on the registered Mac. The deployed image and executor ran in isolated OrbStack containers with separate pairing, state and no production writes. A local relay admitted each OpenCode prompt into the same SQLite ledger before forwarding it. Nine requests matched nine model attempt logs including routing and hedges. The finalist ran through the RCA experiment adapter with standard service tier. Only the deployed service imposed its application deadline. Execution environments differ and provider latency cannot be isolated.

Each pair used identical registered source digests, the same step, the same Python sandbox, and the same Reader export in landscape. A missing answer shows the real error and retry screens. There is no expanded answer in that case. The independent Sol reviewer saw the actual compact, expanded and continued frames for delivered answers. Generated answer clips are replays after delivery. The dashboard resolves the selected answer receipt separately from model call keys. Check both players and verdicts with [the browser flow](holdouts.lua). Published reports are run-8b8da7be6325dca4 on desktop and run-ca3c85b476786480 on phone.

Verification used 15 calls, bringing the window to 56/60. The three combined answers freed three reserved slots. Nine incumbent attempts consumed one fewer than reserved. Reported tokens total 176,997 during verification. Seven interrupted or cancelled requests lack usage. No additional tuning is permitted on these families.
