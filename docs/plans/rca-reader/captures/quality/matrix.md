# Python verification on the original browser captures

[Machine-readable results](python.json) · [Prompt preflight](README.md) · [Service revision](https://github.com/nuesslerm/mobile-learning-app/commit/fe6249650)

The same 16 browser and task pairs ran with all three inputs, twice per input. The 96 submissions used 42 local and 54 hosted calls. A repeat reuses the first result, including when comparing the original baseline. The three Firefox Oranges repeats in the preflight data now inherit that score too.

| Input | Baseline first | Verified first | Baseline latest | Verified latest |
|---|---:|---:|---:|---:|
| AX | 15/16 | 14/16 | 16/16 | 15/16 |
| Screenshot | 13/16 | 12/16 | 5/16 | 14/16 |
| Hybrid | 14/16 | 13/16 | 14/16 | 13/16 |

Screenshot follow-ups recovered nine more cases. Each mode lost one first-press success overall. This single sample per input cannot separate sampling variation from the effect of tuning. The owner subsequently [chose hybrid](../README.md#browser-default).

## Holding the RCA deployment constant

Twelve of the 16 pairs also match on RCA target. Chrome and Firefox each split Flight Discount and Rotting Oranges across local and hosted services. This gives 12 complete and 8 partial groups by browser, task and target in the dashboard. The partial groups remain available for inspection.

| Input | First correct | Latest correct | Recovered | Lost |
|---|---:|---:|---:|---:|
| AX | 10/12 | 11/12 | 1 | 0 |
| Screenshot | 10/12 | 12/12 | 2 | 0 |
| Hybrid | 10/12 | 10/12 | 0 | 0 |

| First press | Median first visible code on passing answers (10 per mode) | Median settlement across all 12 |
|---|---:|---:|
| AX | 12.34 s | 14.81 s |
| Screenshot | 12.15 s | 30.36 s |
| Hybrid | 12.63 s | 29.43 s |

Group the [rows](python.json) by browser, case and target. Keep the groups with all six submissions and select step 1. Measure from submission to the first observed code (`ms.code`) for passing answers and to settlement (`ms.completion`) for every answer. A visible fragment can precede a complete solution by many seconds.

## Verification

The checker ran each submitted program with isolated inputs, including the complete standard-input entry point. Calling only the function missed the outer print in Projects. Both affected rows preserve the original checks alongside the corrected ones. A pass requires a complete response, all small checks and a larger input. Of 373 small checks, 340 passed. Four submissions hit the time limit. The remaining failures include missing imports, a tuple unpacking error and an incorrect update to a cumulative sum.

On December 31 the owner requested a fresh start for local recordings. This batch retains scores, timings and recording hashes only. First code is the first nonempty code observed by the harness. A dash means no new observation.

| Submission | RCA | Routing | Checks | Large input | First code | Report |
|---|---|---|---:|---|---:|---|
| `proof-chrome-coins-ax-1` | complete | root | 4/4 | pass | 13.17 s | `run-a5e264799c9c1d8e` |
| `proof-chrome-coins-ax-2` | complete | repeat | 4/4 | pass | — | `run-d80fcaec3c5eea94` |
| `proof-chrome-coins-hybrid-1` | complete | root | 4/4 | pass | 15.83 s | `run-866459e3e6184671` |
| `proof-chrome-coins-hybrid-2` | complete | repeat | 4/4 | pass | — | `run-599a94012185ba57` |
| `proof-chrome-coins-image-1` | complete | root | 4/4 | pass | 14.65 s | `run-b35c4045d69f730e` |
| `proof-chrome-coins-image-2` | complete | revision | 4/4 | pass | 25.51 s | `run-25b1f6148de81243` |
| `proof-chrome-dice-ax-1` | complete | root | 5/5 | pass | 7.96 s | `run-9d73f7a5ef968d56` |
| `proof-chrome-dice-ax-2` | complete | repeat | 5/5 | pass | — | `run-415809573afaf170` |
| `proof-chrome-dice-hybrid-1` | complete | root | 5/5 | pass | 13.72 s | `run-93377742b101819b` |
| `proof-chrome-dice-hybrid-2` | complete | repeat | 5/5 | pass | — | `run-63326036ca569abd` |
| `proof-chrome-dice-image-1` | complete | root | 5/5 | pass | — | `run-fb8ae06bb514745f` |
| `proof-chrome-dice-image-2` | complete | repeat | 5/5 | pass | — | `run-e588a7a7932f8c89` |
| `proof-chrome-flight-ax-1` | complete | root | 4/4 | pass | 11.26 s | `run-51a464ddc15b517a` |
| `proof-chrome-flight-ax-2` | complete | repeat | 4/4 | pass | — | `run-07d18fca9fe88e01` |
| `proof-chrome-flight-hybrid-1` | complete | root | 0/4 | — | 11.22 s | `run-38e0203d57983aae` |
| `proof-chrome-flight-hybrid-2` | complete | repeat | 0/4 | — | — | `run-b5ecd3b586788fd8` |
| `proof-chrome-flight-image-1` | failed | root | 0/0 | — | — | `run-3607df6070ec3bbb` |
| `proof-chrome-flight-image-2` | failed | revision | 0/0 | — | — | `run-c15dfd34c275f79e` |
| `proof-chrome-merge-ax-1` | complete | root | 3/3 | pass | 7.40 s | `run-e340d1f93552cca1` |
| `proof-chrome-merge-ax-2` | complete | repeat | 3/3 | pass | — | `run-3d2eb43ab2e0cd36` |
| `proof-chrome-merge-hybrid-1` | complete | root | 3/3 | pass | 14.28 s | `run-c1993786a6145991` |
| `proof-chrome-merge-hybrid-2` | complete | repeat | 3/3 | pass | — | `run-844b3bd512f142b1` |
| `proof-chrome-merge-image-1` | complete | root | 3/3 | pass | 12.32 s | `run-7836261f6151e1c5` |
| `proof-chrome-merge-image-2` | complete | repeat | 3/3 | pass | — | `run-c2cb5eecc1a20617` |
| `proof-chrome-oranges-ax-1` | complete | root | 5/5 | pass | 9.76 s | `run-76dd7b1207ae4b6f` |
| `proof-chrome-oranges-ax-2` | complete | repeat | 5/5 | pass | — | `run-30b39b6f887ad83e` |
| `proof-chrome-oranges-hybrid-1` | complete | root | 5/5 | pass | 11.15 s | `run-513d3683a7d40345` |
| `proof-chrome-oranges-hybrid-2` | complete | revision | 5/5 | pass | 19.09 s | `run-25b2af38fb66f4bf` |
| `proof-chrome-oranges-image-1` | complete | root | 5/5 | pass | 13.33 s | `run-3044b039c0b5d53e` |
| `proof-chrome-oranges-image-2` | complete | revision | 5/5 | pass | 27.77 s | `run-3fd9c85c9d276bb0` |
| `proof-chrome-product-ax-1` | complete | root | 4/4 | pass | 15.94 s | `run-1ca035d3e62032c8` |
| `proof-chrome-product-ax-2` | complete | repeat | 4/4 | pass | — | `run-df9a12099e827304` |
| `proof-chrome-product-hybrid-1` | complete | root | 4/4 | pass | 10.88 s | `run-39d3cca325677e18` |
| `proof-chrome-product-hybrid-2` | complete | repeat | 4/4 | pass | — | `run-5bf5f21e916d5653` |
| `proof-chrome-product-image-1` | complete | root | 4/4 | pass | 10.49 s | `run-5ba0daafe795fbd9` |
| `proof-chrome-product-image-2` | complete | repeat | 4/4 | pass | — | `run-2470894a09c3e9ab` |
| `proof-chrome-projects-ax-1` | complete | root | 3/3 | pass | 11.04 s | `run-e40023d10845916f` |
| `proof-chrome-projects-ax-2` | complete | repeat | 3/3 | pass | — | `run-ece69871b3eb3cb7` |
| `proof-chrome-projects-hybrid-1` | complete | root | 3/3 | pass | 16.82 s | `run-966a3aa485b1e522` |
| `proof-chrome-projects-hybrid-2` | complete | repeat | 3/3 | pass | — | `run-4339a52e0aef6a92` |
| `proof-chrome-projects-image-1` | complete | root | 3/3 | pass | 17.42 s | `run-342f471f9a039d41` |
| `proof-chrome-projects-image-2` | complete | repeat | 3/3 | pass | — | `run-7eb2c7d59e5a6b81` |
| `proof-chrome-ranges-ax-1` | complete | root | 3/3 | pass | 16.12 s | `run-d7c26f848318a2c5` |
| `proof-chrome-ranges-ax-2` | complete | repeat | 3/3 | pass | — | `run-a976e739e42d56a4` |
| `proof-chrome-ranges-hybrid-1` | complete | root | 1/3 | — | 19.41 s | `run-7afb3cc69a5bb22f` |
| `proof-chrome-ranges-hybrid-2` | complete | repeat | 1/3 | — | — | `run-0dca4c908f43aae7` |
| `proof-chrome-ranges-image-1` | complete | root | 3/3 | pass | 11.98 s | `run-3b8bd807e0c0fdee` |
| `proof-chrome-ranges-image-2` | complete | repeat | 3/3 | pass | — | `run-0d175be9d723cf10` |
| `proof-chrome-route-ax-1` | complete | root | 3/3 | pass | 13.09 s | `run-3d42000e5ee2848a` |
| `proof-chrome-route-ax-2` | complete | repeat | 3/3 | pass | — | `run-4d6b6e2576893b4e` |
| `proof-chrome-route-hybrid-1` | complete | root | 3/3 | pass | 13.63 s | `run-467bf6c16fc61a07` |
| `proof-chrome-route-hybrid-2` | complete | repeat | 3/3 | pass | — | `run-44b544e6ac2dfb35` |
| `proof-chrome-route-image-1` | complete | root | 1/3 | — | 13.15 s | `run-88a2d267423de938` |
| `proof-chrome-route-image-2` | complete | revision | 3/3 | pass | 17.76 s | `run-33b5a2e3428671c8` |
| `proof-chrome-substring-ax-1` | complete | root | 5/5 | pass | 6.45 s | `run-55a642348efbe305` |
| `proof-chrome-substring-ax-2` | complete | repeat | 5/5 | pass | — | `run-772fde753161ae77` |
| `proof-chrome-substring-hybrid-1` | complete | root | 5/5 | pass | 9.27 s | `run-76830ea8c20fcdbc` |
| `proof-chrome-substring-hybrid-2` | complete | repeat | 5/5 | pass | — | `run-2bb88bcb88194e28` |
| `proof-chrome-substring-image-1` | complete | root | 5/5 | pass | 9.79 s | `run-1cdcc8ad1992ebc2` |
| `proof-chrome-substring-image-2` | complete | repeat | 5/5 | pass | — | `run-fa6fa28dd0981c59` |
| `proof-chrome-tree-ax-1` | complete | root | 4/4 | pass | 13.38 s | `run-e09d74470026ac6a` |
| `proof-chrome-tree-ax-2` | complete | repeat | 4/4 | pass | — | `run-9fa7ed77ce464f9f` |
| `proof-chrome-tree-hybrid-1` | complete | root | 4/4 | pass | 11.62 s | `run-fd550597a665f627` |
| `proof-chrome-tree-hybrid-2` | complete | revision | 4/4 | pass | 21.05 s | `run-3ad7dcb7c3197e12` |
| `proof-chrome-tree-image-1` | complete | root | 2/4 | — | 12.53 s | `run-4627da6e5dba1c60` |
| `proof-chrome-tree-image-2` | complete | revision | 4/4 | pass | 16.64 s | `run-4ff4fa1ca5840630` |
| `proof-chrome-water-ax-1` | failed | root | 0/0 | — | — | `run-5cd384b17381b323` |
| `proof-chrome-water-ax-2` | complete | revision | 5/5 | pass | 17.66 s | `run-94f108ec2135a9be` |
| `proof-chrome-water-hybrid-1` | complete | root | 5/5 | pass | 9.82 s | `run-995802ff8aeadc8e` |
| `proof-chrome-water-hybrid-2` | complete | revision | 5/5 | pass | 18.43 s | `run-c930db4c39e49b19` |
| `proof-chrome-water-image-1` | complete | root | 5/5 | pass | 11.84 s | `run-6a1df8a23db7bec5` |
| `proof-chrome-water-image-2` | complete | repeat | 5/5 | pass | — | `run-97a4be8024e8c31d` |
| `proof-chrome-words-ax-1` | complete | root | 4/4 | pass | 11.59 s | `run-a3f062a502c736fa` |
| `proof-chrome-words-ax-2` | complete | repeat | 4/4 | pass | — | `run-c748a7b8c63e9c9e` |
| `proof-chrome-words-hybrid-1` | complete | root | 0/4 | — | 12.92 s | `run-5bd1da2376e461cd` |
| `proof-chrome-words-hybrid-2` | complete | repeat | 0/4 | — | — | `run-8629eb249f94b2f1` |
| `proof-chrome-words-image-1` | complete | root | 4/4 | pass | 23.71 s | `run-dab2b98d9ccfc410` |
| `proof-chrome-words-image-2` | complete | revision | 4/4 | pass | 27.75 s | `run-8a54f314f70ae9ea` |
| `proof-firefox-flight-ax-1` | complete | root | 4/4 | pass | 20.36 s | `run-2f51a42407358a6e` |
| `proof-firefox-flight-ax-2` | complete | repeat | 4/4 | pass | — | `run-a20491971b1ef9a5` |
| `proof-firefox-flight-hybrid-1` | complete | root | 4/4 | pass | 13.11 s | `run-b9f8dcaa2d67ecef` |
| `proof-firefox-flight-hybrid-2` | complete | repeat | 4/4 | pass | — | `run-f3852954704ed3cf` |
| `proof-firefox-flight-image-1` | failed | root | 0/0 | — | — | `run-edcde66eacf525b2` |
| `proof-firefox-flight-image-2` | complete | revision | 3/4 | — | 28.50 s | `run-06e801d3364df4da` |
| `proof-firefox-oranges-ax-1` | complete | root | 5/5 | pass | 11.88 s | `run-a4cdc9cb197b54cb` |
| `proof-firefox-oranges-ax-2` | complete | repeat | 5/5 | pass | — | `run-49ab95b55a028af1` |
| `proof-firefox-oranges-hybrid-1` | complete | root | 5/5 | pass | 16.92 s | `run-89c2f1a07c0b8520` |
| `proof-firefox-oranges-hybrid-2` | complete | repeat | 5/5 | pass | — | `run-189c6f5f2a063745` |
| `proof-firefox-oranges-image-1` | complete | root | 5/5 | pass | 24.32 s | `run-2fb3261eab081061` |
| `proof-firefox-oranges-image-2` | complete | revision | 5/5 | pass | 21.62 s | `run-192f51456bd33c27` |
| `proof-firefox-tree-ax-1` | complete | root | 0/4 | — | 12.62 s | `run-decef010cdf6bc45` |
| `proof-firefox-tree-ax-2` | complete | repeat | 0/4 | — | — | `run-f1aad49b90a40918` |
| `proof-firefox-tree-hybrid-1` | complete | root | 4/4 | pass | 8.95 s | `run-c67ff3bc2d8fca92` |
| `proof-firefox-tree-hybrid-2` | complete | repeat | 4/4 | pass | — | `run-644e2a053e446e00` |
| `proof-firefox-tree-image-1` | complete | root | 4/4 | pass | 12.81 s | `run-65c55f3a6108277a` |
| `proof-firefox-tree-image-2` | complete | revision | 4/4 | pass | 20.28 s | `run-cf388c5bc08b8d67` |


## Code selection audit on January 1

Compared the retained answers with program hashes from the two 96-submission matrices and the 24 preflight submissions. The Chrome Dice screenshot and its repeat shared one answer with two Python blocks. The first appeared under Answer. Scoring the block under Code instead passed all five checks and the one-million-step input in 114 ms. The original 9.179 s observation matched the earlier snippet, so the first Code timestamp is unknown. The result counts are unchanged. The local AX Word Break trial also contained a mislabeled C++ template in Question. Its Code block passed four checks and the 300-character case. The scorer now selects only a Python fence under Code.
