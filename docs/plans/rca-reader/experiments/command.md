# Planning a Reader comparison

Run `wf rca experiment plan` from the checkout. The default [screen](../../../../backend/remote-chat-agent/service-core/experiments/screen.json) selects four matched captures. Pass another JSON file as the last argument to narrow the screen. The default definition projects 36 generation calls and leaves 24 of the initial 60 available for follow-ups, repetitions and judgments. Timing and token estimates come from the earlier text-only experiment. They are provisional. Plan resolution uses no provider access.

Each candidate contains an ordered list of stages. Independent stages can run concurrently. Use a named [pipeline](../../../../backend/remote-chat-agent/service-core/experiments/pipelines.json) or supply that array directly. Set the stage model and effort to fixed values or inherit them from the candidate. A condition such as `"when":{"stage":"consistency","result":"fail"}` can only reference a declared dependency. Cost is an upper bound including conditional calls before admission limits.

The [revision registry](../../../../backend/remote-chat-agent/service-core/experiments/prompts.json) references the existing Rust builders for the Reader material and routing instructions. Stage templates add only the instructions specific to the comparison. The resolved revision covers the template, schemas and builder sources. Bump the semantic version for a new prompt and retain the prior record. The plan includes the checkout revision. Model names are requested identities until the provider confirms them.

## Replay without inference

Use an archived hybrid capture JSON from the desktop replay and a complete, multiline Reader answer for that case. Choose an existing private directory outside the web server and repository. Only the aggregate JSON is safe to share.

```sh
wf rca experiment smoke "$capture" "$answer" "$private"
wf rca experiment timing "$capture" "$answer" "$private"
```

The smoke invocation feeds recorded lines into native Claude Code and Codex session protocols, checks the image and prompt against their wire representation, then observes the Reader event stream in memory. A failure remains a failure. The same saved answer drives each graph for a scheduling check. Its content is unsuitable for comparing stage quality. The test host is built with Cargo's development dependencies. It cannot reach a provider in playback mode.

The timing invocation advances a paused clock at native message delivery. The earlier checkpoints retain their own answer hashes. A separate cancellation is recorded without completion time. The score here is Reader structural validity. Production still applies the existing 30-second limit. Compare the [graph recording](C2.cast) and [clock recording](C3.cast).

## Admission and reuse

```sh
wf rca experiment budget-check "$private"
wf rca experiment reuse "$capture" "$answer" "$private"
```

These commands create disposable databases for offline acceptance tests only. Use one persistent study database for all paid work. Each admitted call occupies a slot before dispatch, including cancelled, failed and interrupted calls. The session that reserved the slot owns the result. A new process opening an abandoned request records the interruption and cannot send the request again. Failed attempts never become cache hits. Keep both the database and neighboring private files on restart.

Claude and Codex each have one in-flight slot. Sol and Astra share the latter. An applicable window below the reserve after projected use blocks admission. When projections are unavailable, preserve known limits, flag uncertainty, and enforce the explicit invocation cap. Token counts are diagnostic. The [budget check](C4.cast) uses synthetic usage figures.

[Stage reuse](C5.cast) requires a matching effective stage, input history, repetition, runtime and upstream result identities. A change to explanation instructions invalidates the dependent check even if the replayed text is identical. A cache hit returns the original receipt without a new timing sample.

## Score the historical controls

`wf rca experiment history` reads the [isolated Python results](../captures/quality/single-solver.json), [Reader pair checks](../captures/quality/python.json), [Workers follow-ups](../captures/quality/attempts.json) and a [saved independent vision review](../captures/journeys/review/README.md). It re-scores their archived observations. The command does not execute historical model output. Each row has an ID and either an output hash or a review reference. A null field is unknown.

- Rotting-mini-low passed five standalone vectors. All five required calls failed because the answer lacked the Solution class.
- Flight-codex-low passed four checks in 31.36 seconds. It missed the 30-second target.
- The Chrome Flight screenshot lacked five sections. The Coins follow-up changed the code despite a repeat reference and passing original solution.
- The Chrome Workers callcheck revision omitted the string overload specified in the follow-up. Whether an unrelated prior requirement was preserved remains unknown.
- The [independent Oranges review](../captures/journeys/review/README.md) found a one-minute label on a cell two steps away. Missing or self-only judgments never qualify an answer for promotion.

[Deterministic readback](D1.cast) covers 55 historical solver rows and four additional controls. They have different evaluation tasks. Do not mix them into a single pass rate.

### Compare settings

Publish the Reader report with `wf test publish <report> --out <catalog> --no-record`. Run `wf rca experiment dashboard <catalog>`, serve the catalog on loopback and open **Model experiments** from benchmark history. The [browser flow](study.lua) expects the catalog URL in `url` and an output path in `out`. The [recording](D2.mp4) compares archived text runs. Inspect opens the requested invocation. Back returns to the comparison. A Reader call without a matched score is separate from stand-alone historical trials. Video links seek to invocation start relative to the recording offset. Request files resolve from a private loopback catalog only. Never distribute that directory.

### Selection and rollback

Run `wf rca experiment decision-check <private-directory>` to verify promotion in a disposable study without inference. The hypothesis, exact configurations, matched observation keys and gates are registered in SQLite before comparison. Compare at least two distinct matched observations. Require every candidate check, including independent beginner review and preservation of earlier constraints. Reject missing data, duplicate comparisons, exploratory ranks, cache hits and regressions. Promote a repaired failure or a median usable or completion time reduction of at least 10% with neither median slower. The study stores the prior selection atomically. Use `wf rca experiment rollback <study-directory>` to restore it. This selection is local to the study.

Stop admitting work at the budget, after two revisions without meaningful gain, or when the checked sample passes every gate and meets the median targets of 10 and 20 seconds and the p95 completion target of 45 seconds. These sample checks cannot establish population reliability.

### Live hybrid screen on the Mac

Keep one durable owner-only directory across all phases and restarts. Store private capture JSON as `{case}-{step}.json` with both presses of oranges, flight, water and workers. The Mac needs signed-in Claude Code and Codex subscriptions. The plan reads their CLIs without inference and freezes the eight captures. Inspect the projected calls and remaining allowance first.

```sh
wf rca experiment prepare "$study" "$inputs"
wf rca experiment screen "$study" pilot
wf rca experiment screen "$study" all
wf rca experiment results "$study"
```

Pilot runs the first two Oranges settings. All resumes the same 36-call screen. It skips terminal keys including failures. The CLI starts independent Claude and Codex queues. A provider failure stops its queue for investigation. Keep the same study to continue. Login configuration stays with each CLI. The debug example uses the RCA session driver with a fresh temporary working directory per call. The private directory holds the ledger, request, response and timed events. Never publish it. CLI identity checks and quota signals are recorded separately. An unknown projected percentage requires the explicit invocation cap. This does not guarantee a precise subscription balance.

`results` checks the stored hashes, replays the Python reference vectors under the macOS sandbox and reports all stored observations. A Python fence becoming available is a parsing milestone. It does not by itself prove correctness or visibility on a device. Flight uses stdin. Oranges and Water require Solution methods, with independent checks of standalone algorithms. Worker design checks are provisional until reviewed.

Pass the private study directory as the second argument to `wf rca experiment dashboard <catalog> [study]` for measured settings and their scorecards. For a private local viewer, put only the referenced UUID request files in the loopback catalog's `requests` directory. Never share that catalog. See the [live screen](screen.md).

### Matched follow-ups and optimization

After the screen, follow [the finalist replay procedure](finalists.md) using the same study directory. Inspect the [declared change](../../../../backend/remote-chat-agent/service-core/experiments/optimization.json) before the next phase.

```sh
wf rca experiment optimize "$study" plan
wf rca experiment optimize "$study" run
wf rca experiment results "$study"
# Replay the four new receipts in individual Reader homes and collect compact and expanded PNGs.
wf rca experiment optimize "$study" judge "$frames"
wf rca experiment results "$study"
wf rca experiment optimize "$study" decide
```

The plan previews a fixed comparison. Run registers it before the first admission and schedules four generations. Judge uses two paired, independently authored reviews with the same frame directory layout as the finalists. Decide stores the outcome. Missing evidence retains the baseline. A resumed run after that decision returns it without provider calls. See [measurements and limitations](optimization.md).

### Held-out Python regression suite

[Version 1 tasks and provenance](python-v1.json) · [Outcomes](regression.json) · [Replay](F1.cast)

Run `wf rca experiment regression` on macOS to validate the references, equivalence checks and negative controls. Run `wf rca experiment regression answers.json` with a JSON object mapping each task ID to Python source without fences. Check `passed` and individual case checks. A successful command can report a failed submission. An incomplete map fails validation. Use the dataset digest to compare identical versions. Keep version 1 immutable and publish a new version for any change to a task, reference or vector.

The holdout was authored after the prompt decision. It has no entries in the optimizer catalog. Give future candidates only the problem and starter where applicable. Keep references, defects and scores out of optimization feedback. For the fee tests we require both correct implementations to pass and four faulty implementations to trigger an assertion. Runtime errors do not count as detecting a defect. The recorded negative submission uses an empty admission list, the original broken offset function and an empty test. These are control results, with no inference about unseen model performance.

## Private answer review

Run `wf rca experiment dashboard "$catalog" "$study" --include-answers` only for a private catalog. This reuses the saved answers and scores without calling a model. It includes the extracted Python, explanation sections, review feedback and prompt additions for matching revisions. Generated answers can quote the problem. Keep this catalog private and keep the original receipts outside the served tree.

For reviewed images, copy the verified judge inputs into `clips/<receipt>-compact.png` and `clips/<receipt>-expanded.png` before publishing. The approved video uses `clips/<receipt>.mp4`. Missing media stays unavailable. Publishing without the flag omits answer text. Publish public reports into a separate directory because rebuilding the index does not delete media.
