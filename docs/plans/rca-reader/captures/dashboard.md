# Reproduce the Reader benchmark review

Use the [approved frames and journeys](https://github.com/nuesslerm/mobile-learning-app/issues/146). Keep recordings, report data and source material on the private report host.

1. For a small deterministic contract check, run `cargo test --manifest-path clis/Cargo.toml -p pipeline --test flow reader_recordings_get_a_replay_alongside_the_usual_report`. It publishes an archived pass, a recorded pass followed by a timeout and a device-only recording. Republishing must preserve the older score without offering a recording or duplicating the current run.
2. For browser review, take a private copy of the January 1 catalog, its metrics history and the indexed bundles. Keep that input fixed. Run `wf test publish <original Flight harness directory> --out <copy> --ran-on mac --no-record` with the final scored RCA trace alongside the original harness report and the publisher built from the revision under test. Expect the same run ID, `run-926ac579e3ab6083`. Serve that output on loopback with video range requests. Check the two bookmarked entry points in the issue. The snapshot contains 514 runs and 558 observations. Newer catalogs can differ.
3. Attach `wf browser test` to a fresh 1280 × 950 Chromium page via `--cdp-endpoint`. Use a device scale of one. Record each journey and use named screenshots at each change of view. Repeat with a narrow viewport. Publish each harness directory to a separate private evidence folder with `wf test publish` so recordings of the dashboard cannot change its totals.
4. Compare the unscaled browser captures with the corresponding Figma frames. Check the header, navigation, column alignment, readable values, wrapping, visible actions and the time axis. Compare frozen frames at the same video time. Verify cursor motion and scrolling in the recording. Keep missing-data and small-sample cases separate from the Python example.

## Browser acceptance

From the repository root, point `REPORT` at the loopback copy above, `CDP` at an isolated Chromium session with a 1280 × 950 viewport and `OUTPUT` at an empty private directory.

```sh
wf browser test docs/plans/rca-reader/captures/dashboard.lua \
  --cdp-endpoint "$CDP" --env url="$REPORT" --env out="$OUTPUT" --test-output-dir "$OUTPUT"
wf test publish "$OUTPUT" --out "$PRIVATE_EVIDENCE" --no-record
node --experimental-strip-types --test clis/pipeline/data/rca/distribution.test.mts
```

Compare the captured screens to the linked frames at 100% zoom. At 390 px, confirm the revision selectors remain readable, tables scroll within their panels and the waterfall stacks below the recording. Also check a masked recording and a missing video. The former must never request private context. The latter must still let the reviewer inspect event times.
