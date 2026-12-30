# R5c · Map and touch

[Scrub the code](map.mp4) · [Reduce Motion](reduced.mp4) · [Split view](split.png) · [Everything fits](full.png) · [Last column](end.png) · [Accessibility frames](accessibility.json)

The reader is running at `/reader` in a reader-only production-mode Metro build, Expo Go 58.0.7 on the iPhone 14 Pro simulator (05396DAA-D1B0-4E52-A592-E90667D4EBF6), landscape 852 × 393 pt, iOS 27.0. The input is synthetic Word Ladder II. The regular run `run-d594d3914a421d3a` used the reader changes in this commit on f0fb66ee9 alongside concurrent RCA work. The reduced-motion run `run-9680c73fe9622707` used the same touch handling before the last-column break adjustment. Both produced local reports. The separate metrics sink returned HTTP 400.

Tap the ends of the map in Explanation. Close Explanation and let the full spread dim. The thumb covers the entire short solution. One touch restores both controls. The long example uses dense, full comments, 18 pt and three columns. Scrub across and back, tap the far end, then enter Explanation and jump to the last line. The final return clears the map. The recordings include settling time after gestures. Reduce Motion was enabled in iOS Settings for the second run, then restored to off.

Figma is on the left at one pixel per point. The map component is a fragment. Its separate scrub target exports as a blank hit area, so the end pair uses the visible map reference. The live bars reflect actual wrapped and folded lines. The map is 44 pt high compared with the reference's 52 pt, to match the controls. In split view the right edge is at x=418, eight points inside the 426 pt pane. Its center is at y=349 versus y=348 for the arrows. The accessibility snapshot checks labels and geometry. VoiceOver speech was not tested.
