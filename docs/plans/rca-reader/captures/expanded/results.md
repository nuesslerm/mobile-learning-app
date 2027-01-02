# B4 · Reader answers before tuning

[Source corpus](README.md) · [Steps and matched pairs](results.json) · [Programs and checks](programs.json) · [Live pilot](../comparison/hosted.md) · [Separate controls](../comparison/local.md)

Each sequence has two presses. A sequence passes if either press met all task requirements. The latest column also counts regressions after the second press. Times show median settlement across both presses.

| Group | Input | Sequences | First pass | Pass within two | Latest correct | Median |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Chrome | ax | 18 | 12 | 13 | 13 | 12.08 s |
| Chrome | screenshot | 18 | 10 | 11 | 5 | 59.11 s |
| Chrome | hybrid | 18 | 11 | 11 | 11 | 40.70 s |
| Combined | ax | 23 | 15 | 16 | 16 | 13.11 s |
| Combined | screenshot | 23 | 13 | 14 | 5 | 59.35 s |
| Combined | hybrid | 23 | 14 | 14 | 14 | 40.71 s |
| Firefox | ax | 5 | 3 | 3 | 3 | 16.46 s |
| Firefox | screenshot | 5 | 3 | 3 | 0 | 60.58 s |
| Firefox | hybrid | 5 | 3 | 3 | 3 | 53.01 s |
| LeetCode | ax | 10 | 9 | 10 | 10 | 12.91 s |
| LeetCode | screenshot | 10 | 7 | 8 | 3 | 60.62 s |
| LeetCode | hybrid | 10 | 9 | 9 | 9 | 41.22 s |
| Competitive | ax | 6 | 6 | 6 | 6 | 11.12 s |
| Competitive | screenshot | 6 | 6 | 6 | 2 | 59.93 s |
| Competitive | hybrid | 6 | 5 | 5 | 5 | 35.95 s |
| Design notes | ax | 7 | 0 | 0 | 0 | 16.34 s |
| Design notes | screenshot | 7 | 0 | 0 | 0 | 58.88 s |
| Design notes | hybrid | 7 | 0 | 0 | 0 | 57.03 s |

AX solved all 16 algorithm sequences. Hybrid saved a press on Chrome Water, lost to AX twice and tied on the other 20 sequences. No design note met all requirements. A repeat reuses the first result. Screenshot revisions frequently lost an earlier correct solution.

Use the 36 live pilot samples and the 102 real expansion samples. Exclude the 30 preflight samples. Compare identical browser, case and mode keys in the two captures. The 69 sequences cover 18 Chrome windows and five Firefox windows per mode. The full acquisition corpus remains available separately.

Run `node --test results.test.mts` here to check source identities, timings, program hashes, per-step verdicts and group totals.
