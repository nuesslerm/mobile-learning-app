# Reader benchmark evidence

[Final pipeline decision](decision.md) · [Held-out comparisons](held.md) · [Development cases](campaign.md) · [Private history](https://ch-hg4fr66cj4.taila61461.ts.net:8898/trends.html#history)

## January 2 baseline

The [sanitized snapshot](snapshot.json) includes the 514 journey records and 81 measured experiment rows used by the January 2 prototype. The 59 additional archived study entries already serve as comparison references. The snapshot omits private prompts, original input, answers, reviewer prose, payloads and recording URLs. Recording flags describe availability in the private source catalog.

The [desktop recording](before-desktop.mp4) and [iPhone 14 Pro browser recording](before-mobile.mp4) show the two old entries at revision 917f55015. Compare the [desktop history](before-desktop-history.png) and [experiment cards](before-desktop-experiments.png) with the [phone history](before-mobile-history.png) and [phone cards](before-mobile-experiments.png). The short phone recording shows the destination. The initial screen is preserved separately. The [baseline journey](baseline.lua) taps Model experiments as a user would. Directly opening a second hash on the same document caused the phone harness to wait for a document transition. An earlier fixture also lacked the match keys needed to show the cards. The final fixture retains those keys.

The harness published both reports to a separate private catalog. Desktop run-fa8f39bfd02a068a and phone run-107eb1628ad8e566 passed. No source material or private report directory is published here.

## Routes and normalization

- The old trends history and tests group recordings by name and revision. Outcomes, scope and results use submissions. Comparison, matrix, traces, answers and regressions match comparable observations. The recording page targets a run ID and press. Keep these links working.
- The experiments route loads the study export alongside the catalog. Deep links may carry a study, a comparison pair, an individual call, a rendering and playback state. Private invocation details live behind request IDs. Preserve study controls for comparison without counting them again as changes.
- The index separates the 68 journey records with no named benchmark. Among 446 named tests, 44 have both initial and follow-up scores. The earlier cohort therefore contains 490 scored submissions with 340 passes. Its 137 latest-answer failures differ from the 150 failed submissions. A missing grade is unknown.
- The 52 exploration rows and matched controls remain available to the study. For the seven named changes, use the treatment rows and attach follow-ups by the recorded parent key. Twenty submissions yield 16 latest answers. Twelve fail explanation and zero fail code. New exports can name their benchmark, hypothesis, stable identity, role and revision. A new named change needs no entry in the earlier phase vocabulary.

## Reproduction

Run `node --experimental-strip-types --test clis/pipeline/data/rca/*.test.mts` from the checkout. The [test recording](index.cast) covers the snapshot, new export, overlapping and missing grades, and follow-up controls. Run `cargo test --manifest-path clis/Cargo.toml -j 2 -p pipeline --test flow reader_recordings_get_a_replay_alongside_the_usual_report` for the real report publisher.

For the baseline journey, serve the pre-change trends page on loopback with the snapshot recordings in its data block and the experiment rows in the adjacent experiment export. Run `wf browser test` with the baseline Lua file and the url and out environment arguments. Use a separate headless 1280 × 950 page via the desktop endpoint, then the iphone-14-pro screen preset with bezel. Publish harness reports outside the input catalog to avoid counting the verification itself.

## History and submissions

The [desktop](history-desktop.mp4) and [phone](history-phone.mp4) journeys start from both previous entry points, narrow 462 tests to two, inspect both presses, return, reset an empty result and check oldest-first iOS history. The [archive journey](submissions.mp4) follows the second press of Flight to its 61.90 s checkpoint, returns to the highlighted link and checks a metrics-only benchmark.

Use the same browser harness and publication procedure with the current publisher, the recorded catalog and the private experiment export. Run [history](history.lua) at both sizes and [submissions](submissions.lua) on desktop. The videos start with the live harness recording followed by the captured checkpoints held for readability. The local reports are `run-5bb3866b6eaa6cd9`, `run-d30a5b300b777b38` and `run-27b27f8ed3823259` respectively. A cached version of the previous dashboard initially obscured the return marker. The archive journey uses a distinct entry query to isolate that navigation.

## Performance and failure details

The [desktop](performance-desktop.mp4) and [phone](performance-phone.mp4) recordings show the two review denominators, all submissions, failure reasons, timings and scopes. The local reports are `run-c1273bf969e45e02` and `run-34e44a70b7d00edf`. Reproduce with [the performance journey](performance.lua) on the same full catalog. The older archive has 68 unscored harness observations with no answer card. A regression test now covers their inclusion without assigning an answer grade. Serve each publication with caching disabled or start a fresh headless session to avoid stale history entries.

The [cause journey](causes.lua) opens the seven global causes, 54 benchmark-specific combinations and ten daily combinations in the [recorded desktop check](causes.mp4), local report `run-9bc84c2e1d1b1bb4`. Its expected counts came from the archived report before this change. It checks the denominator and both ends of each result list. The original findings drive classification in the full report. The compact snapshot omits those findings, so it only tests the aggregate scored and unknown counts. The review and submission populations stay separate. The historical benchmark and date picker scopes the archive.

## Paired outcomes

The [desktop journey](comparison.lua) and [recording](comparison-desktop.mp4) cover 84 unique Python pairs out of 96 submissions on each side. The two revisions passed 68 and 71 respectively. The 59 stable passes, 12 recoveries, nine regressions and four stable failures account for all pairs. There were 38 paired code-visible samples. Each regression opens its evidence. The archived Python comparison has only metrics, so the recorded Flight pair verifies both playback paths. A tie with changes in both directions, a missing baseline and a comparison without regressions use real iOS groups.

The [phone journey](paired-phone.lua) and [recording](comparison-phone.mp4) check both verdict columns in the follow-up list. The local reports are `run-b807a37d5a8748aa` and `run-a7b815b47ea33c6a`. Run against the same published archive as the history checks. The publication flow also covers a split stage with a versioned prompt, usage and private fields excluded from public output.

## Replay evidence

The [desktop](replay-desktop.mp4) and [phone](replay-phone.mp4) recordings use a [synthetic arithmetic mismatch](replay-control.json) and the [masked iPhone cue](../captures/journeys/cues/iphone). Run [the browser check](replay.lua) with both cues published into a redacted subdirectory under the test origin and the control copied to its experiments.json. The two local reports are `run-74ca954300ea8f1b` and `run-9a3344ab20b353e0`. The control checks the actual wait condition, two different reasons for failure and the failed vector number. The masked recording checks that a model event cannot open a private request.

[The private desktop check](private-replay.lua) passed as `run-1c7044d09a078322` on loopback with the original Workers call, its later ungraded preview and a saved Word Break answer. It opens the request inspector and checks the recorded response. Keep that report, its recording and request files private. The old review clips were captured after generation. They play independently from the measured generation waterfall. Only synchronized Reader recordings use the shared media clock.

## Synchronized playback

[Desktop recording](playback-desktop.mp4) · [phone recording](playback-phone.mp4) · [metrics-only route](playback-metrics.mp4). Local browser reports were `run-72076c15fdfe7103`, `run-0ba4eaeee6b86477` and `run-3a9aa57f6a71dcbc`. Run [the desktop journey](playback.lua) against the full archive with [the event check](playback-events.html) copied alongside rca.html. The harness limits key presses to text entry. The event check dispatches keyboard and speed change events to the published page, waits for real video seeks and checks the video time, URL and trace against the recording start at 202 ms and submission at 744 ms. It checks both submissions. Drag and horizontal wheel use the harness directly.

Flight has 68 events and seven calls. Its first and second code checks were 4/4 and 3/4. Both answers were incomplete. The real iOS follow-up has 160 events and ten calls. [The phone journey](playback-phone.lua) uses the separate masked iOS cue in the redacted folder and checks touch seeks and vertical scrolling at 2×. These iOS recordings lack a measured start offset, so their clocks are labeled estimates. [The return journey](submissions.lua) also checks an archive without video.

## Side by side

[The desktop journey](side-by-side.lua) opens the recorded Shared Workers follow-up from the Sol replay. [The recording](side-desktop.mp4) shows two renderings, aligned trace events, separate code and explanation reviews and an invalid initial-vs-follow-up link. The [phone check](side-phone.lua) jumps from the pinned submission to its counterpart and back to the original replay in [the phone recording](side-phone.mp4). Reports are `run-74da029afd89ea7d` and `run-c5d166d9f2f67511`.

For the [control check](side-controls.lua), copy [the dropdown integration page](paired-events.html) next to rca.html. The [recording](side-controls.mp4) and local report `run-1e165819058e9caa` cover seeking to unequal end frames, an unscored preview, changing model, study and reasoning, and keeping a missing clip missing. Model calls finished in 15.37 s on Sol low and 19.46 s on Sonnet medium. Each met all nine requirements. The original explanation reviews differed. These two observations cannot isolate a model effect because reasoning also changed.

## Investigating a failed check

[Desktop](investigation-desktop.mp4) · [phone](investigation-phone.mp4) · [browser journey](investigate.lua). Local reports are `run-afc306bd45b83b2e` and `run-e93409b4b25111ad`. Copy [the investigation records](investigations.json) alongside the private experiments.json and the redacted control export for this exercise. Each record belongs to a submission, output and layout. The frame viewer checks the recorded image digests. The two independent readings are a Codex review of these archived images and answers. They leave the original scores intact. The sum example is an explicitly synthetic consistency failure.

The Shared Workers prompt change from 981e3faa to 4916f3bf recovered the Sonnet explanation while preserving all nine requirements on this follow-up. The same change on Sol still needs work. Its diagram includes the default and the string and record forms are compatible. Its compact view omits an explanation of credentials and clips the final bullet. The evidence supports a compact readability failure. It does not establish a contradiction between the forms.

## Shared routes

[Desktop](navigation-desktop.mp4) · [phone](navigation-phone.mp4) · [masked journeys](legacy-journeys.mp4). Reports are `run-a7e60930ca4d86ce`, `run-4fbd5418006a609b` and `run-7e6e68571ef7cee2`. Copy [the browser navigation test](route-events.html) next to rca.html and run [navigation](navigation.lua). It exercises history.back, history.forward and reload inside a same-origin frame. It checks the restored link and keyboard focus, a shared selection and scroll offset, the historical experiment URL, both recording identities, rendering details, clip time and elapsed time. The desktop table scrolls internally. The phone scrolls the page. The filter contrast check uses the browser's computed colors.

[The older journey route](legacy-journeys.lua) exercises the same history and test rows on the masked catalog. The [full archive return path](submissions.lua) passed as `run-e081a2e71cd0edf7` and the [phone filter check](history.lua) passed as `run-382727f4f2bc70c6`.

## Publication walkthrough

[Desktop](walkthrough-desktop.mp4) · [iPhone 14 Pro browser device](walkthrough-phone.mp4) · [sanitized build](sanitized.mp4) · [report extracts](publication-reports.json)

The [owner walkthrough](walkthrough.lua) follows the [five frames](https://www.figma.com/design/P9VpLY9qly1lKgIr0GeSvT/Reader-performance-%E2%80%A2-Comparing-Python-runs?node-id=172-25489) from history through the failed Shared Workers follow-up to Sol low beside Sonnet medium and the unscored rendering. The desktop retains the two columns, checks and waterfalls. The phone stacks the same evidence. Paired playback adds separate clocks when the clip was recorded after generation. The [sanitized check](sanitized.lua) also opens a masked journey and verifies the request exclusion.

Run each with `wf browser test` and supply `--env url=<dashboard root> --env out=<screenshot folder>`. The report extracts cover the local copies first and the hosted copies last. The Mac used a loopback HTTP redirect for the first navigation to each hosted URL because the harness normally routes tailnet names through a sandbox SOCKS proxy. All hosted pages and media were served over the owner's tailnet. Each video ends with held screenshots from that run.

The private export preserved all 140 previous rows and linked 15 more historical Reader calls. The sanitized export retained 136 matching configuration cards without private answers, reviews, request bodies or clips. The server returned partial content on range requests, denied anonymous access and returned 404 for direct request-file and directory probes. These export and navigation checks made zero model calls.

## Independent RCA stages

[Recorded controls](stage-check.cast) · [results](stage-check.json) · [stage settings](stage-pins.json) · [admission and CLI flows](stage-budget.cast) · [hosted desktop](stages-desktop.mp4) · [hosted phone](stages-mobile.mp4)

The original split prompt pair omitted three required sections. Before scoring, solution and explanation advanced to 1.0.1. Solution supplies Question, Code, Sources and Walkthrough. Explanation supplies Answer, Example, Takeaway and Cost. Combined, the renderer and the grading criteria stayed fixed. The same dispatcher handles provider playback and admitted native turns. Each provider emits Reader edits as it parses them. The dispatcher records the first fenced Python block and nonempty answer separately, without treating either timestamp as a screen observation. The CLI writes a private incremental stream per submission.

Run `wf rca experiment graph-check <inputs> <new-study>` with the registered private inputs. The simulated provider holds one branch until the other produces usable content. An extra capture arrives during that interval and independently queues on the occupied subscription. On the first implementation this returned busy. The queued follow-up now completes with its own history. Opposite orders yielded identical answers. The dependent trial passed the code to its second request and skipped repair. A failed stage blocked both dependents. Reuse emitted no new latency. All six controls used zero inference. Their durations describe playback and parser work only.

Run `wf rca experiment dashboard <catalog> <new-study> --include-answers` in a separate private catalog. In [the browser check](stages.lua) set split, combined, dependent, blocked and cached to the IDs for code-first, follow-up, dependencies, blocked and reuse. Hosted reports were `run-f920861f8194dc85` and `run-97c9cb6228dcc049`. The two screen sizes show each stage, its state, queue and provider events. Unavailable tokens and cost remain unknown.

For a zero-inference preview use `wf rca experiment trial <inputs> <study> C wheel 1 plan`. The decision ledger separates the four allowances, reserves before each dispatch and charges interrupted and failed attempts. The budget control exhausted each bucket using simulated failures, reopening the ledger between attempts. The CLI rejects verification inputs during architecture work.
