# Water explanation review

The Sol Fast answer in the teaching comparison (call `5d396c56`) passed the
program checks and failed the independent review. The third bullet was clipped
and the prose did not show how the two limits determine water depth.

| Change on the same initial hybrid capture | Code | Vision | Generation |
| --- | --- | --- | ---: |
| Sol Fast 1.1, repeat 5 | Pass | Fail | 13.82 s |
| Sol Fast 1.2, colored squares | Pass | Fail, ambiguous picture | 12.88 s |
| Sonnet 1.1, repeat 5 | Pass | Fail | 9.75 s |
| Sonnet 1.2, colored squares | Pass | Fail, reversed labels | 6.46 s |
| Sol Fast 1.1, repeat 6 | Pass | Fail | 13.19 s |
| Sol Fast 1.3, labeled bars | Pass | Fail, missing trace and overlapping UI | 12.09 s |
| Same 1.1 output, updated Reader | Unchanged | Fail | Replay |
| Same 1.3 output, updated Reader | Unchanged | Pass | Replay |

The last comparison reused both receipts. Sonnet assessed compact and expanded
frames with the original rubric. The Reader draws a cross-section from three
heights, calculates the level and depth, and traces the running maxima from
the same numbers. The problem preview omits the appended source paragraph.
The bottom map disappears when all lines fit. This is one case, with no basis
for changing models or claiming a speed improvement.

## Reproduce

Use the prepared private study. Run `wf rca experiment refine <study> plan`
or `diagram <study> plan` and inspect the proposed settings. Replace `plan`
with `run` for fresh answers. Replay each receipt using the teaching journey,
then use `judge <frames>` on its two screenshots. After changing Reader, replay
both diagram receipts and use `diagram <study> rerender <new-frames>` once.
Use the same prompt builder revision for a whole comparison. The production
prompt now also requests the basin format, so a new study has new prompt hashes.

Keep the original verdicts and media. In the private catalog put the new clips
and verified screenshots next to them with the suffixes `-updated.mp4`,
`-updated-compact.png` and `-updated-expanded.png` after the receipt.
Export with `wf rca experiment dashboard <catalog> <study> --include-answers`.
