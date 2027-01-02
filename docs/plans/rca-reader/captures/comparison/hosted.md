# B3 · Live browser captures

[Step results](hosted.json) · [Programs and checks](hosted-checks.json) · [Readbacks](hosted-readback.json) · [Acquisition](acquisition.json)

Each sequence has two presses. A sequence passes if either press met all task requirements. The latest column also counts regressions after the second press. Times show median settlement across both presses.

| Group | Input | Sequences | First pass | Pass within two | Latest correct | Median |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| All | ax | 6 | 4 | 4 | 4 | 13.32 s |
| All | screenshot | 6 | 3 | 3 | 0 | 60.53 s |
| All | hybrid | 6 | 4 | 4 | 4 | 48.07 s |
| flight | ax | 2 | 2 | 2 | 2 | 11.88 s |
| flight | screenshot | 2 | 2 | 2 | 0 | 60.55 s |
| flight | hybrid | 2 | 2 | 2 | 2 | 33.32 s |
| oranges | ax | 2 | 2 | 2 | 2 | 12.91 s |
| oranges | screenshot | 2 | 1 | 1 | 0 | 60.63 s |
| oranges | hybrid | 2 | 2 | 2 | 2 | 48.07 s |
| workers | ax | 2 | 0 | 0 | 0 | 21.56 s |
| workers | screenshot | 2 | 0 | 0 | 0 | 47.48 s |
| workers | hybrid | 2 | 0 | 0 | 0 | 55.48 s |

Replay the hosted set inputs for Oranges, Flight and Workers in both browsers. Match each acquisition ID to its receipt and source readback. The scoring fields distinguish a useful partial answer from a complete result. Validate the [case expectations](../pilot.json) and rerun `node --test reader.test.mts` from this directory.
