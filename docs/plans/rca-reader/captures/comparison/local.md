# B3 · Matched controls

[Step results](local.json) · [Programs and checks](local-checks.json) · [Readbacks](local-readback.json) · [Acquisition](acquisition.json)

Each sequence has two presses. A sequence passes if either press met all task requirements. The latest column also counts regressions after the second press. Times show median settlement across both presses.

| Group | Input | Sequences | First pass | Pass within two | Latest correct | Median |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| All | ax | 6 | 2 | 5 | 3 | 30.19 s |
| All | screenshot | 6 | 1 | 3 | 2 | 60.47 s |
| All | hybrid | 6 | 3 | 3 | 1 | 56.25 s |
| flight | ax | 2 | 1 | 1 | 0 | 27.24 s |
| flight | screenshot | 2 | 1 | 1 | 0 | 59.24 s |
| flight | hybrid | 2 | 2 | 2 | 0 | 59.80 s |
| oranges | ax | 2 | 1 | 2 | 1 | 30.45 s |
| oranges | screenshot | 2 | 0 | 0 | 0 | 60.47 s |
| oranges | hybrid | 2 | 1 | 1 | 1 | 55.44 s |
| workers | ax | 2 | 0 | 2 | 2 | 32.00 s |
| workers | screenshot | 2 | 0 | 2 | 2 | 56.80 s |
| workers | hybrid | 2 | 0 | 0 | 0 | 54.18 s |

Replay the local equal inputs for Oranges, Flight and Workers in both browsers. Match each acquisition ID to its receipt and source readback. The scoring fields distinguish a useful partial answer from a complete result. Validate the [case expectations](../pilot.json) and rerun `node --test reader.test.mts` from this directory.

[e-chrome-flight-ax-visible-1](reader/e-chrome-flight-ax-visible-1.mp4) · [e-chrome-flight-ax-visible-2](reader/e-chrome-flight-ax-visible-2.mp4) · [e-chrome-flight-hybrid-visible-1](reader/e-chrome-flight-hybrid-visible-1.mp4) · [e-chrome-flight-hybrid-visible-2](reader/e-chrome-flight-hybrid-visible-2.mp4) · [e-chrome-flight-image-1](reader/e-chrome-flight-image-1.mp4) · [e-chrome-flight-image-2](reader/e-chrome-flight-image-2.mp4) · [e-chrome-oranges-ax-visible-1](reader/e-chrome-oranges-ax-visible-1.mp4) · [e-chrome-oranges-ax-visible-2](reader/e-chrome-oranges-ax-visible-2.mp4) · [e-chrome-oranges-hybrid-visible-1](reader/e-chrome-oranges-hybrid-visible-1.mp4) · [e-chrome-oranges-hybrid-visible-2](reader/e-chrome-oranges-hybrid-visible-2.mp4) · [e-chrome-oranges-image-1](reader/e-chrome-oranges-image-1.mp4) · [e-chrome-oranges-image-2](reader/e-chrome-oranges-image-2.mp4) · [e-chrome-workers-ax-visible-1](reader/e-chrome-workers-ax-visible-1.mp4) · [e-chrome-workers-ax-visible-2](reader/e-chrome-workers-ax-visible-2.mp4) · [e-chrome-workers-hybrid-visible-1](reader/e-chrome-workers-hybrid-visible-1.mp4) · [e-chrome-workers-hybrid-visible-2](reader/e-chrome-workers-hybrid-visible-2.mp4) · [e-chrome-workers-image-1](reader/e-chrome-workers-image-1.mp4) · [e-chrome-workers-image-2](reader/e-chrome-workers-image-2.mp4) · [e-firefox-flight-ax-visible-1](reader/e-firefox-flight-ax-visible-1.mp4) · [e-firefox-flight-ax-visible-2](reader/e-firefox-flight-ax-visible-2.mp4) · [e-firefox-flight-hybrid-visible-1](reader/e-firefox-flight-hybrid-visible-1.mp4) · [e-firefox-flight-hybrid-visible-2](reader/e-firefox-flight-hybrid-visible-2.mp4) · [e-firefox-flight-image-1](reader/e-firefox-flight-image-1.mp4) · [e-firefox-flight-image-2](reader/e-firefox-flight-image-2.mp4) · [e-firefox-oranges-ax-visible-1](reader/e-firefox-oranges-ax-visible-1.mp4) · [e-firefox-oranges-ax-visible-2](reader/e-firefox-oranges-ax-visible-2.mp4) · [e-firefox-oranges-hybrid-visible-1](reader/e-firefox-oranges-hybrid-visible-1.mp4) · [e-firefox-oranges-hybrid-visible-2](reader/e-firefox-oranges-hybrid-visible-2.mp4) · [e-firefox-oranges-image-1](reader/e-firefox-oranges-image-1.mp4) · [e-firefox-oranges-image-2](reader/e-firefox-oranges-image-2.mp4) · [e-firefox-workers-ax-visible-1](reader/e-firefox-workers-ax-visible-1.mp4) · [e-firefox-workers-ax-visible-2](reader/e-firefox-workers-ax-visible-2.mp4) · [e-firefox-workers-hybrid-visible-1](reader/e-firefox-workers-hybrid-visible-1.mp4) · [e-firefox-workers-hybrid-visible-2](reader/e-firefox-workers-hybrid-visible-2.mp4) · [e-firefox-workers-image-1](reader/e-firefox-workers-image-1.mp4) · [e-firefox-workers-image-2](reader/e-firefox-workers-image-2.mp4)
