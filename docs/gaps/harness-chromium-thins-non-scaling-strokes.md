---
status: open
area: browser-harness
paths:
  - "clis/cdp/src/infrastructure/launch.rs"
  - "frontend/libraries/skin/src/core/charts/ChartKit.tsx"
opened: 2026-12-31
last_verified: 2026-12-31
links:
  - "https://github.com/nuesslerm/mobile-learning-app/issues/141"
---

# The harness's Chromium paints a non-scaling stroke 1/dpr wide

The browser the harness starts (Playwright build 1234, Chromium 151.0.7922.34, both the full browser and the headless
shell) paints an SVG stroke marked `vector-effect="non-scaling-stroke"` in device pixels: at the phone presets' pixel
ratio of 3 a 1.5 px line is 0.5 px wide and a `4 4` dash is a third as long. Chrome 159.0.8154.113 on the same Mac
paints the same page at 1.5 px. Measured on a three-drawing probe page at a pixel ratio of 3, with and without
`Emulation.setDeviceMetricsOverride`: a 6 px non-scaling stroke is 6 device pixels high in Chromium 151 and 18 in Chrome
159; a plain 6 px stroke is 18 in both. So every screenshot and recording from the harness drew such a line too thin.

Found while judging the design library's chart states (#141, C4): the Figma drawing held the 1.5 px the code asks for
and the harness's picture did not.

What was done: the shared chart kit no longer uses a non-scaling stroke on the web. It draws a plot in shares of its
box with plain strokes, which every version paints alike; native keeps the stretched view box. No other source uses
`non-scaling-stroke`.

Next: take a Playwright whose Chromium paints it right (159 does; the first version that does is not known), then the
web branch of the chart kit can go if one drawing path is wanted. A source that adds `non-scaling-stroke` before then
is drawn thin by the harness.
