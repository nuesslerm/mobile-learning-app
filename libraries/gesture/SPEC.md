# Gesture: stroke sampling and distortion

One algorithm, two implementations: `clis/cdp/src/infrastructure/attached.rs` (`stroke_samples`, `transform_path`) and
`frontend/libraries/gesture-geometry/src/core/strokePath.ts` (`strokeSamples`, `transformPath`). `cases.json` is the
contract; both run it (`clis/cdp/tests/gesture_cases.rs`, `frontend/libraries/gesture-geometry/src/core/__tests__/sharedCases.test.ts`).

- **Samples:** the path's first point, then `perSegment` evenly spaced points on every segment; straight, or a
  Catmull-Rom spline through the points (a two-point path is straight either way; the end spans repeat the end points).
- **Transform:** truncate (keep the first fraction by length), reverse, scale about the bounding box's centre, offset,
  then wobble (a seeded jitter, mulberry32, that leaves the endpoints put; seed 1 when none is given), in that order.
- **Errors:** `stroke: a path needs at least 2 points, got N`, `stroke: samplesPerSegment must be a positive integer, got N`,
  `stroke: truncate must be in (0, 1], got F`, `stroke: scale must be a non-zero number, got F`.

`cases.json`: `tolerance`, and `cases` of `op` (`samples` or `transform`), `points`, `curve` and `perSegment` or `transform`,
and `expect` (points) or `error` (message).
