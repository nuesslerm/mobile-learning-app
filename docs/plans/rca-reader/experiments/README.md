# Reader experiment results

[Experiment history on the test Mac](http://127.0.0.1:8896/trends.html#experiments) · [Phone walkthrough](history.mp4) · [Failure investigation](failures.mp4)

Start with a change, then choose **Before** or **After** for a case. In the replay, expand the reviewed screens to see what the judge saw. **Explanation** and **Code** have independent verdicts. For example, a function can pass every input test and still miss the required class method. The history page links directly to the failed explanations and failed programs. A missing review contributes to neither the passes nor the failures.

The [comparison](teaching.lua) and [failure](failures.lua) checks use the private catalog from the [runbook](command.md). Use the iPhone 14 Pro browser preset with the document frame and set the harness URL to the experiment history. The tests use saved results without generating new answers.

The [Water comparison](refinement.md) keeps the first review and the new
Reader review separate. Use **Change settings** to compare model, effort,
prompt, speed, input, step and study. Each choice resolves to a recorded
configuration. Check the highlighted differences and matched count before
attributing a change to the prompt. The [mobile review journey](reader-review.lua)
opens the comparison and checks expanded evidence and Back on the same phone preset.

Share the current page address after selecting a run, opening a review or
seeking the recording. The replay parameter `t` is milliseconds from the
waterfall origin. An experiment clip uses milliseconds from the start of its
trimmed video. Links contain navigation state only.

For an unmasked archived replay, a private `answers.json` next to the video
can provide the answer. Set `run` to the replay ID and `steps` to a map keyed by
submission number. Each entry accepts `answer` from the experiment export
(`code` and `explanation`) and an optional `review` with `identity`, `pass`,
`reason`, `diagram` and `glanceable`. Supply only the checked answer for that
step. Keep source captures and credentials out. Without this file the replay
shows the recorded check counts and marks unavailable evidence explicitly.


[Follow-up on Sonnet explanations and Sol Fast](teaching.md) · Two matched problems, eight code passes and no full beginner passes.

[Runbook](command.md) · [Machine-readable handoff](delivery.json) · [Terminal verification](F2.cast) · [Issue 145](https://github.com/nuesslerm/mobile-learning-app/issues/145)

**Keep the existing Reader settings.** Sol low had the strongest observed correctness among finalists. Sonnet medium delivered code sooner. A targeted instruction about the Python entry point did not improve correctness on fresh pairs. Both versions failed beginner review on Water and Oranges. Nothing qualified for automatic promotion.

|Evidence|What it measures|Replay|
|---|---|---|
|[Screen](screen.md) · [JSON](screen.json)|36 initial hybrid calls across nine settings|[Ranking](E1.mp4)|
|[Finalists](finalists.md) · [JSON](finalists.json)|52 total generations including the screen, with four visual assessments|[Browser](E2-browser.mp4) · [iOS](E2-ios.mp4)|
|[Prompt change](optimization.md) · [JSON](optimization.json)|Four new matched generations, two independent review calls and the actual decision|[Browser](E3.mp4)|
|[Holdout](python-v1.json) · [JSON](regression.json)|Implementation, debugging and test-writing controls with no inference|[Terminal](F1.cast)|
|[Inspection](inspection.md)|Private payload lookup, playback and trace correlation|[Timeline](D2.mp4) · [Final comparison](F2-dashboard.mp4)|
|[Hosted verification](delivery.json)|Saved Oranges answer in a clean Linux service on the Mac test host|[Reader](F2-host.mp4)|

## Interpreting the results

The 54 exploration calls included 52 answers and two visual reviews. The six routine calls included four answers and two reviews. The combined 1,769,486 reported tokens include provider-reported cached usage. They cannot establish subscription cost. The shared Codex window and Claude admission checks enforced the configured reserve wherever measurable. Missing projections or percentages leave uncertainty. The invocation limits still apply.

Across the two separate phases, 53 of 56 generations passed deterministic correctness and 49 finished by 30 seconds. Only one of eight targeted rendered answers passed the complete visual rubric. The other 48 have no visual grade. Repetitions and revisions share four tasks, with targeted judging on three of them. These counts do not estimate population reliability. The dashboard's pass count measures deterministic correctness. Inspect the explanation score separately. CLI code availability and completion exclude rendering. The replay videos exercise already completed answers.

## Reproduce without inference

Follow [the setup and commands](command.md). Use a private, existing study and a multiline answer saved from its Oranges receipt. Create the scratch directory with mode 0700. No subscription sign-in is needed to exercise the recorded path.

```sh
wf rca experiment plan
wf rca experiment smoke "$study/oranges-1.json" "$answer" "$scratch"
wf rca experiment results "$study"
wf rca experiment decision-check "$scratch"
wf rca experiment regression
wf rca experiment dashboard "$catalog" "$study"
```

Open [the private dashboard on the test Mac](http://127.0.0.1:8896/trends.html?study=145#experiments) while its loopback server is running. To rebuild, publish a private Reader report with `wf test publish "$report" --out "$catalog" --no-record` first. Use a separate owner-only catalog. Copy the specific UUID requests referenced by the results to its requests directory for inspection and serve only that catalog on loopback. Keep the study and raw payloads off public hosts. Archived end-to-end trials have synchronized replays. Isolated calls only have timing and private receipts unless a separate device replay was recorded.

The persisted decision retained answer 1.0.0 in the Sonnet medium comparison. Replaying the completed decision charged zero calls. A qualifying change stores its predecessor. Run `wf rca experiment rollback "$study"` only to restore a previously promoted study selection. The [exercise](D3.cast) verified promotion and recovery on disposable data. There is no production rollback to perform.

## Hosted check

Built the service at [b9f80a8e6](https://github.com/nuesslerm/mobile-learning-app/commit/b9f80a8e6ef676c54a9c6fa93e23e8229aa87632) from a Git archive with the repository Dockerfile's rcabuilder stage and two Cargo jobs. Copied the resulting executable into the existing Reader test runtime image on OrbStack, Linux arm64. Ran an isolated service with a fresh private home, disposable pairing credentials, a loopback port and no executor or provider credentials. The existing deployments were left in place.

The health revision matched. The headless browser paired over the real API, verified the WebSocket and selected receipt, scrolled the explanation, expanded it, opened the formula and inspected the source. The clip omits setup and the source screenshot. The dashboard video plays at half speed. A fresh export of the results matched the earlier output byte for byte. All 56 dashboard receipts resolved locally. The service logs contained no test credential, embedded image or solution identifier. Three private replay checks, the normal 30-second worker deadline test and the CLI help flow passed. No mobile source changed for this issue.

See the [individual failure investigations](investigations.md) for the follow-up on Water, Oranges and SharedWorker.
