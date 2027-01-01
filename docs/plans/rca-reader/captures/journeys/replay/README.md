# Reader replay dashboard

[Open the redacted examples](https://nuesslerm.github.io/mobile-learning-app/reader-replays/rca.html) · [Watch the controls](dashboard.mp4) · [Run the same browser test](dashboard.lua)

Use the selector to switch between recordings. Scroll over the video, filmstrip or waterfall to scrub. Drag the filmstrip to pull a frame under the orange line. A row or metric jumps to its event. Zoom keeps the current frame in view. Play runs all three views on the same clock. The arrow keys step by 100 ms and Shift changes that to one second.

**Recording test · pass** means the interaction ran. Score the generated code separately. The [iPhone and web runs](../cues/README.md) represent a two-press hybrid journey and a history restoration. The simulator frame sample follows settlement. The first delta means RCA streamed output. Neither is an exact measure of the first frame painted. Parallel model attempts overlap and must not be added together.

## Publish a recorded run

Run `wf test publish "$RUN" --out "$OUT"` or use the harness publisher. For recorded scripts named with a reader, rca or cmla path component, the normal report and a synchronized replay ship together. Other scripts opt in by including `rca.json`. The output JSON and bundle give the relative replay path. Open `$OUT/rca.html` for the index or `$OUT/<runId>/rca.html` for a single run. Keep the adjacent video. A directory can also be served over HTTP with range support. No dependency or remote script is required.

The [trace](../cues/iphone/rca.json) is a small allowlist of timing measurements to write next to [report.json](../cues/iphone/report.json) before publication. Every time is an integer in milliseconds relative to the harness's startedMs. The optional originMs places zero at the first submission. The optional videoStartMs maps the first frame to that clock. Without it the publisher uses the recorded start call or labels the estimate. A span has a name, kind, startMs and endMs, plus optional detail and failed. Equal times mark an instant. Use capture for the sender, model for provider attempts, token for the first nonempty text received from one call, stream or delta for RCA, reader or paint for observation, and settle for terminal state. Harness calls come directly from the report. Missing measurements appear as dashes. A run without a trace still has the device waterfall.

Keep source text, credentials, private URLs and raw service logs out of the sidecar. A replay inherits the recording's visibility. Only the two reviewed excerpts in this folder's sibling cues directory are published to the public site. Never point the site generator at an unreviewed output directory.

## Reading a model call

Select a row for the press, approach, attempt and timing. In the iPhone example the first text at 6.268 s belongs to L1. The milestone at 24.346 s belongs to L3. A chunk can contain many tokens. The Reader frame after settlement is an upper bound on when content appeared. The 29.81 s wait overlaps inference while the test waits for all approaches.

Keep each model followed by its text and section spans in the sidecar, with the same model name in their detail. The chart preserves these relationships before sorting events by time. To describe waits, include a `waits` array of name and detail in the order of the report's extended waits. A missing predicate stays unknown.

For a controlled local debug run on Unix, set `RCA_PRIVATE_REPLAY_DIR` to an absolute, owner-only directory outside the input recording folder. Use a private, loopback-only server with that directory at `/requests`. Each request gets a UUID file. Include only its `request_id` as `requestId` on the model span. **View prompt & context** loads the body on demand, including any images RCA supplied to the executor. Provider-internal additions are outside this trace. Release builds never write these files. Avoid serving this directory on a shared machine and remove it when finished. Do not copy it into a publication or upload an unreviewed recording.

The updated browser check took 6.0 s at 1464 × 964 and verified the wait and L3 marker in addition to scrubbing and playback (`run-35a08519f85c4509`). A local-only browser check opened a newly recorded Flight request and found the actual tutor instructions and task context in 1.7 s (`run-256b1e235be7f0cd`).

## Compare two-press runs

Choose the experiment, expand the matched count and select a press from the task table. Give scored runs an explicit `sample` in `rca.json`. Use a separate experiment for every tested build, corpus, language and control group. The harness revision can differ from the service revision. Specify the service revision explicitly. If it is unavailable, the dashboard separates recordings by harness revision. A run with neither revision stays outside matched counts.

```json
{
  "sample": {
    "experiment": "Python · verification",
    "revision": "fe6249650",
    "task": "flight",
    "browser": "chrome",
    "target": "hosted",
    "mode": "hybrid",
    "step": 1,
    "passed": false
  }
}
```

Record the verdict on the answer available after that press. A repeated answer retains its score. Use `ax`, `screenshot` and `hybrid` as modes and 1 or 2 as steps. Missing or duplicate entries exclude that case from the matched comparison. Keep them in the task list for diagnosis. Model work adds call durations, including hedges. Overlapping calls make that sum larger than wall time. Timings use only the first press and show how many observations were available.

The [verification matrix](../../quality/matrix.md) has 12 complete groups and eight partial groups across deployments. All three inputs passed ten first presses in the matched set. AX passed 11 latest answers, screenshot 12 and hybrid ten. `run-a9a6a855bf3bf9cd` exercised the summary and opened one press in 9.3 s. This sample alone cannot justify a default.

## Investigate a harness report

Open **Harness report** and expand an event in chronological order. Each model row loads its request on demand on the local machine. The media fragment starts at submission and ends one second after the last result observation when both ends are known. The original video stays available. A capture driver must write screenshots inside the harness output folder so every link travels with its report. Never resolve arbitrary outside paths while publishing.

On December 31 a private replay rebuild copied 830 images onto hard links to themselves. All 830 were restored from independent harness bundles. Another 226 references pointed to sibling folders. Those originals were repackaged with relative links. Fetching and decoding all 1,132 PNGs from 472 local reports took 64 seconds. The publisher now stages each copy before replacing the output. The regression test also edits the published copy to verify independence. Local run `run-be27ae5598be77e8` expanded a model row in the Oranges report and checked both instructions and context in 3.2 s.

## Correlate with OpenTelemetry

Each `reader.generate` span owns one `llm.chat` client span per attempted model. The [OpenInference LLM convention](https://openinf.dev/spec/spans/llm.html) supplies the span kind and model name. Usage uses the numeric fields `reader.usage.input` and `reader.usage.output` because shared logging redacts keys containing “token”. No collector-specific SDK is required. Join the `reader.model_attempt` log to the span by trace and span IDs, then use its opaque request ID in the private viewer.

The local OTLP sink received 26 matching logs and spans under 17 generation parents. Seven had first text and five had usage. Timed-out and cancelled calls can have neither. First text measures the first nonempty text chunk of that attempt. The recorded Reader observations come from sampling and can lag actual video frames. Do not infer frame timestamps from a sampled label.

## Reproduce the site

From the repository root, set OUT to an empty directory and run the following.

```sh
for target in web iphone; do
  wf test publish "docs/plans/rca-reader/captures/journeys/cues/$target" --out "$OUT" --no-record
done
```

The original headless harness run took 4.8 s at 1464 × 964. Its published ID is `run-bedc71ee4f2ea19d`. The first test incorrectly assumed that a swipe to the left produced a negative wheel event. The desktop device scrolls forward in that case. The test now checks the amount moved and the exact positions of the two event jumps. The iOS simulator stores a portrait video of the landscape window. Both the filmstrip and the player use the screen dimensions to rotate it.

## Playback checks

Run [the desktop test](dashboard.lua) on the desktop screen preset and [the phone test](narrow.lua) on the portrait phone preset. Pass the same published page as `url` and the test recording directory as `out`. Both check the initial submission clock and the full recording link. The narrow test scrolls down across the video to a wait condition and back up across the chart after selecting a model. Vertical scrolling must preserve the selected 24.346 s event. A horizontal drag scrubs the timeline. On wider screens a vertical wheel over the video still scrubs.

The first phone run could not reach row five below the fold. Allowing vertical scrolling fixed this but initially changed the selected event when the swipe started. The corrected interaction chooses a row on a tap and only scrubs during a horizontal drag. The phone check took 7.6 s (`run-5795c64886d05239`). All video shown inside this example comes from the two public, masked recordings above.

Local review recordings were retired on December 31 at the owner’s request. The observations and run IDs remain for comparison.

## Latency and accuracy across runs

Open `trends.html` in the same output directory as `rca.html`. Use a separate output directory for each visibility boundary. The publisher keeps `metrics-only.json` there across runs, even as the replay index rolls over. It stores timing, score, run identity and display labels. Use only public labels in a public directory. Never copy a private directory into a Pages build.

- Filters apply across experiments. The overview includes incomplete responses and excludes missing observations from each percentile. Accuracy counts only explicit boolean answer scores. The recording verdict says whether the harness worked.
- Select a baseline and candidate. Comparisons match one unique submission on each side per task, source browser, input mode, press, service target and Reader device. A trace needs a measurement on both sides. A score needs two evaluations. The denominator can differ between rows. Check the underlying evaluation method before attributing a change to the backend.
- Trace times start at submission. The first model text is the earliest nonempty text event. Model and harness durations give one observation per run, the longest call of that kind. The nearest-rank p95 is the slowest sample when there are fewer than 20. Simultaneous calls can overlap.
- The input comparison uses only candidate groups with all six unique scores. Leave all inputs and both presses selected. Call time sums recorded durations including overlapping attempts. It measures work and can exceed elapsed time.
- Run details link to available replays. Follow-ups are labelled separately. Times use Europe/Berlin, including daylight saving time. Browser Back and Forward restore changes of selection and filter.

The December 31 aggregate keeps Python and design notes. In the 84 matched Python submissions the baseline passed 68 and the candidate passed 71. Twelve recovered and nine regressed. Completion p95 rose from 30.191 s to 30.844 s. Code appeared sooner at p95 in the 38 pairs with both observations, from 24.86 s to 23.71 s. Only 12 of 20 candidate groups matched across all six scores. These exploratory results do not settle the default.

The desktop browser check `run-bad89054dc9394bf` verified the totals, matching, first trace label and p95, candidate input counts and AX follow-up filter. Reproduce the distribution checks with `node --test clis/pipeline/data/rca/distribution.test.mts`.

## Score two presses in one recording

For a two-press harness journey, include both verdicts in the same `rca.json`. Set `firstSample` to the initial sample with `step: 1` and `sample` to the follow-up with `step: 2`. Both use the same fields and must identify the same experiment, revision, task, input mode, browser and target. Set `originMs` and `secondOriginMs` to the respective submission times in milliseconds since the harness started. Use `outcome: "wrong_output"` when an executable check returns the wrong result. The public report only keeps recognized outcomes and allowed score fields.

Run the usual `wf test publish`. Both results link to the same video. Trends separates spans at the second submission and computes latency relative to each submission, excluding the time spent reading the first explanation. The recording count stays at one. Without matching samples and a later second timestamp, the report keeps the supplied single score.

The local browser check `run-e1b56f03e5a7163a` filtered [one Flight recording](http://127.0.0.1:8894/trends.html?search=run-ac57dc3f55b26c1f#results) to its first and second presses. The first failed one of four checks. The revision passed all four. An earlier check waited for the offscreen overview chart after jumping directly to the results. The corrected test waits for a visible result cell.

## January 1 · Public playback and the submission clock

The first hosted desktop check opened the newest recording by default. That is the web History replay with no model request and a 221 ms recording offset. The checks now deep-link to the [iPhone submission](https://nuesslerm.github.io/mobile-learning-app/reader-replays/rca.html#run-b019eaf34e28497c) and use the newer recording for the switch to web. Both start at the expected submission time on the iPhone run. The desktop script checks L1 first model text at 6.268 s, L3 first text at 24.346 s and settlement at 29.770 s. The phone script verifies the same L3 selection survives scrolling back up.

| Headless browser layout | Local publication | GitHub Pages |
| --- | --- | --- |
| Desktop | `run-cb837eb0a63fb343` · 6.9 s | `run-e8e4c737463e7312` · 6.2 s |
| Portrait phone | `run-efc5fbda024c388c` · 6.2 s | `run-ea4f07660c1b6c05` · 6.1 s |

The first local load used a stale scratch index after recording cleanup. Both video URLs returned 404. Publishing the two tracked, masked fixtures into a fresh output directory restored byte-range responses (206) and both checks passed. The stale scratch site was also rebuilt. No private captures or requests were added to the public site.
