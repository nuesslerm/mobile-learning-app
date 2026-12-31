# B3 · Matched inputs through local RCA

[Per-step results](local.json) · [Executable candidate results](local-checks.json) · [Source readback](local-readback.json) · [Live-site comparison](hosted.md)

## Reading these results

These are **separate controls** for the [six pilot exercises](../pilot.json). Each task has two views, first in Chrome and then in Firefox. The source page contains only the exercise and the Continue button. The AX-only and hybrid reads use the visible document. The [acquisition report](README.md) describes the checks that matched their text against the page and compared the two image regions. All 24 views passed. Firefox exposes a repeated heading. Leave it in both submissions. The live-site count remains six exercises on two browsers.

Replay the paired inputs under `equal` from [the manifest](acquisition.json). Follow the [same scoring procedure](hosted.md) with the local Mac service, the web Reader and the existing model selection policy. Use keys `ax-visible`, `image`, `hybrid-visible`. The real-site comparison used the private Mac deployment. Do not subtract these times from its measurements to estimate an effect of markup or offscreen text. Network paths and service load differ, and the controls shorten some tasks. Both sets record time to the first qualifying idea separately from a full pass.

In these controls the second view adds requirements. For the grid it specifies the unreachable result. For the flight case it adds a graph and asks where to use the discount. For the notes it specifies the constructor forms, classic default and credentials. The IDE follow-ups supply timing, eviction and mutation details. Score both views against the complete exercise. This lets a correct guess finish in one press and identifies regressions after a follow-up. For the design note, consider all the answer sections including the example. Exclude the repeated question itself.

## What changed on the second press

Of the 36 sequences, six passed on the first press and five more passed for the first time on the second. Only six **ended** with a passing revision. No mode produced a directly usable TypeScript submission. The 72 observation reports and 72 source readbacks all passed, including byte comparisons for the 48 images and exact metadata for the 48 AX documents.

| Mode | First pass | Recovered | Correct at end | Median for both presses | Reported input tokens | Reported USD | Attempts missing usage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| AX | 2/12 | 3 | 3/12 | 32.00 s | 29,369 | 0.02999 | 25/60 |
| Screenshot | 1/12 | 2 | 2/12 | 60.48 s | 242,847 | 0.07357 | 69/120 |
| Hybrid | 3/12 | 0 | 1/12 | 60.17 s | 251,863 | 0.08045 | 60/117 |

Costs exclude unreported attempts. Overall, 114 of 148 isolated checks passed across 34 distinct programs. The test vectors also expose changes hidden by an unchanged overall grade.

- AX led on the grid. Chrome went from three passing vectors to five. Firefox went from five to three when the revision miscounted the minutes.
- Hybrid solved both flight cases on the first press. Five of six follow-ups across modes asked where to apply the discount and became separate questions. The original expected route was a revision. The explicit request makes this a genuinely ambiguous example. One Firefox hybrid design-note follow-up also split. The comparison keeps all six route mismatches.
- The second notes view supplied the details needed for both AX and screenshot to solve both cases. Contrast the [live Google Docs result](hosted.md) where comment text reached AX without the body. The control confirms that this model can use the missing text.
- The AX breaker revisions fixed the slow-provider clock check in both browsers. They were still Python. For all three IDE tasks there is no winner on full correctness. The fastest useful ideas came from hybrid for implementation and debugging, and AX for test writing.
- Nine revisions missed the generation deadline. The [live results](hosted.md) and these controls both show that a fast first idea alone is insufficient to recommend a default. Keep all three modes in the expanded comparison.

## Results by exercise

Each cell gives the number of sequences that passed within two presses, the number with a correct useful idea and the median seconds to that idea among successes. There is one sequence per source browser. A dash means no qualifying observation.

| Exercise | AX | Screenshot | Hybrid |
| --- | --- | --- | --- |
| Grid traversal | 2/2 · 2 · 13.48 | 0/2 · 2 · 15.50 | 1/2 · 2 · 11.15 |
| Competitive programming | 1/2 · 2 · 12.37 | 1/2 · 2 · 15.59 | 2/2 · 2 · 12.44 |
| Design notes | 2/2 · 2 · 10.51 | 2/2 · 2 · 9.11 | 0/2 · 2 · 8.85 |
| Implementation | 0/2 · 2 · 19.02 | 0/2 · 2 · 20.90 | 0/2 · 2 · 14.26 |
| Debugging | 0/2 · 2 · 12.14 | 0/2 · 2 · 14.46 | 0/2 · 2 · 11.04 |
| Test writing | 0/2 · 2 · 10.19 | 0/2 · 2 · 15.07 | 0/2 · 0 · — |
| All | 5/12 · 12 · 13.72 | 3/12 · 12 · 15.50 | 3/12 · 10 · 10.60 |

## Reader evidence

Links open landscape web Reader recordings. Each row starts a fresh conversation. Time starts at the first modeled press. The last column includes the full wait for both submissions.

| Source | Exercise | Mode | First view | Follow-up | First useful correct idea (s) | Pass on press | Settled (s) |
| --- | --- | --- | --- | --- | ---: | ---: | ---: |
| Chrome | batches | AX | [interpretation](reader/e-chrome-batches-ax-visible-1.mp4) | [interpretation](reader/e-chrome-batches-ax-visible-2.mp4) | 14.12 | — | 36.91 |
| Chrome | batches | hybrid | [interpretation](reader/e-chrome-batches-hybrid-visible-1.mp4) | [generation](reader/e-chrome-batches-hybrid-visible-2.mp4) | — | — | 60.37 |
| Chrome | batches | screenshot | [interpretation](reader/e-chrome-batches-image-1.mp4) | [generation](reader/e-chrome-batches-image-2.mp4) | 16.30 | — | 59.40 |
| Chrome | breaker | AX | [interpretation](reader/e-chrome-breaker-ax-visible-1.mp4) | [interpretation](reader/e-chrome-breaker-ax-visible-2.mp4) | 23.39 | — | 40.35 |
| Chrome | breaker | hybrid | [interpretation](reader/e-chrome-breaker-hybrid-visible-1.mp4) | [interpretation](reader/e-chrome-breaker-hybrid-visible-2.mp4) | 8.98 | — | 60.33 |
| Chrome | breaker | screenshot | [interpretation](reader/e-chrome-breaker-image-1.mp4) | [interpretation](reader/e-chrome-breaker-image-2.mp4) | 23.50 | — | 60.51 |
| Chrome | expiry | AX | [interpretation](reader/e-chrome-expiry-ax-visible-1.mp4) | [interpretation](reader/e-chrome-expiry-ax-visible-2.mp4) | 10.97 | — | 34.79 |
| Chrome | expiry | hybrid | [interpretation](reader/e-chrome-expiry-hybrid-visible-1.mp4) | [interpretation](reader/e-chrome-expiry-hybrid-visible-2.mp4) | 13.15 | — | 60.33 |
| Chrome | expiry | screenshot | [interpretation](reader/e-chrome-expiry-image-1.mp4) | [interpretation](reader/e-chrome-expiry-image-2.mp4) | 17.23 | — | 57.76 |
| Chrome | flight | AX | [passed](reader/e-chrome-flight-ax-visible-1.mp4) | [routing](reader/e-chrome-flight-ax-visible-2.mp4) | 15.84 | 1 | 28.82 |
| Chrome | flight | hybrid | [passed](reader/e-chrome-flight-hybrid-visible-1.mp4) | [routing](reader/e-chrome-flight-hybrid-visible-2.mp4) | 13.63 | 1 | 59.24 |
| Chrome | flight | screenshot | [interpretation](reader/e-chrome-flight-image-1.mp4) | [generation](reader/e-chrome-flight-image-2.mp4) | 14.81 | — | 57.92 |
| Chrome | oranges | AX | [interpretation](reader/e-chrome-oranges-ax-visible-1.mp4) | [passed](reader/e-chrome-oranges-ax-visible-2.mp4) | 11.01 | 2 | 26.97 |
| Chrome | oranges | hybrid | [passed](reader/e-chrome-oranges-hybrid-visible-1.mp4) | [passed](reader/e-chrome-oranges-hybrid-visible-2.mp4) | 9.94 | 1 | 54.32 |
| Chrome | oranges | screenshot | [interpretation](reader/e-chrome-oranges-image-1.mp4) | [interpretation](reader/e-chrome-oranges-image-2.mp4) | 15.98 | — | 60.47 |
| Chrome | workers | AX | [partial](reader/e-chrome-workers-ax-visible-1.mp4) | [passed](reader/e-chrome-workers-ax-visible-2.mp4) | 15.16 | 2 | 32.45 |
| Chrome | workers | hybrid | [partial](reader/e-chrome-workers-hybrid-visible-1.mp4) | [generation](reader/e-chrome-workers-hybrid-visible-2.mp4) | 9.02 | — | 55.94 |
| Chrome | workers | screenshot | [partial](reader/e-chrome-workers-image-1.mp4) | [passed](reader/e-chrome-workers-image-2.mp4) | 7.01 | 2 | 53.10 |
| Firefox | batches | AX | [interpretation](reader/e-firefox-batches-ax-visible-1.mp4) | [generation](reader/e-firefox-batches-ax-visible-2.mp4) | 6.27 | — | 38.08 |
| Firefox | batches | hybrid | [interpretation](reader/e-firefox-batches-hybrid-visible-1.mp4) | [generation](reader/e-firefox-batches-hybrid-visible-2.mp4) | — | — | 60.47 |
| Firefox | batches | screenshot | [interpretation](reader/e-firefox-batches-image-1.mp4) | [generation](reader/e-firefox-batches-image-2.mp4) | 13.84 | — | 60.56 |
| Firefox | breaker | AX | [interpretation](reader/e-firefox-breaker-ax-visible-1.mp4) | [interpretation](reader/e-firefox-breaker-ax-visible-2.mp4) | 14.66 | — | 29.12 |
| Firefox | breaker | hybrid | [interpretation](reader/e-firefox-breaker-hybrid-visible-1.mp4) | [generation](reader/e-firefox-breaker-hybrid-visible-2.mp4) | 19.54 | — | 60.45 |
| Firefox | breaker | screenshot | [interpretation](reader/e-firefox-breaker-image-1.mp4) | [generation](reader/e-firefox-breaker-image-2.mp4) | 18.30 | — | 60.61 |
| Firefox | expiry | AX | [interpretation](reader/e-firefox-expiry-ax-visible-1.mp4) | [interpretation](reader/e-firefox-expiry-ax-visible-2.mp4) | 13.32 | — | 25.87 |
| Firefox | expiry | hybrid | [interpretation](reader/e-firefox-expiry-hybrid-visible-1.mp4) | [interpretation](reader/e-firefox-expiry-hybrid-visible-2.mp4) | 8.93 | — | 60.02 |
| Firefox | expiry | screenshot | [interpretation](reader/e-firefox-expiry-image-1.mp4) | [interpretation](reader/e-firefox-expiry-image-2.mp4) | 11.69 | — | 60.53 |
| Firefox | flight | AX | [interpretation](reader/e-firefox-flight-ax-visible-1.mp4) | [routing](reader/e-firefox-flight-ax-visible-2.mp4) | 8.90 | — | 25.66 |
| Firefox | flight | hybrid | [passed](reader/e-firefox-flight-hybrid-visible-1.mp4) | [routing](reader/e-firefox-flight-hybrid-visible-2.mp4) | 11.26 | 1 | 60.36 |
| Firefox | flight | screenshot | [passed](reader/e-firefox-flight-image-1.mp4) | [routing](reader/e-firefox-flight-image-2.mp4) | 16.38 | 1 | 60.56 |
| Firefox | oranges | AX | [passed](reader/e-firefox-oranges-ax-visible-1.mp4) | [interpretation](reader/e-firefox-oranges-ax-visible-2.mp4) | 15.95 | 1 | 33.93 |
| Firefox | oranges | hybrid | [interpretation](reader/e-firefox-oranges-hybrid-visible-1.mp4) | [interpretation](reader/e-firefox-oranges-hybrid-visible-2.mp4) | 12.36 | — | 56.56 |
| Firefox | oranges | screenshot | [interpretation](reader/e-firefox-oranges-image-1.mp4) | [interpretation](reader/e-firefox-oranges-image-2.mp4) | 15.02 | — | 60.47 |
| Firefox | workers | AX | [partial](reader/e-firefox-workers-ax-visible-1.mp4) | [passed](reader/e-firefox-workers-ax-visible-2.mp4) | 5.86 | 2 | 31.55 |
| Firefox | workers | hybrid | [partial](reader/e-firefox-workers-hybrid-visible-1.mp4) | [routing](reader/e-firefox-workers-hybrid-visible-2.mp4) | 8.67 | — | 52.42 |
| Firefox | workers | screenshot | [partial](reader/e-firefox-workers-image-1.mp4) | [passed](reader/e-firefox-workers-image-2.mp4) | 11.20 | 2 | 60.49 |
