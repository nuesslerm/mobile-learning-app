# Can the Reader deliver a useful answer in one attempt?

The [36 submission records](reliability.json) cover two views of the same Workers design proposal. Each pair starts a new problem and adds the second view once. The second view contains additional requirements. It is not a request to rerun the first. Keep these exploratory trials separate from the [Python matrix](matrix.md).

## Where the time went

Across the earlier 346 scored dashboard submissions, 54 timed out. Both solution models ran in 51. Three lacked traces. Among 35 traced follow-up timeouts, the median solver start was 12.6 seconds after submission. That left under 20 seconds in 23 cases. Among 234 two-model base races, Flash finished 182 times, M3 once and neither finished 51 times. Finishing the stream does not prove the program or explanation is correct.

The new trials use service-relative timings in milliseconds. Each first_ms marks that attempt's first output, which can precede usable code or a visible frame. Null means no output observed. End times include cancellation and logging overhead. The 30-second budget applies to the whole submission. Each row lists primary and fallback solution attempts only. Routing, other optimization levels and billing are excluded. Only 22 of 71 attempts reported a price, totaling $0.035792. The other 49 have unknown cost, so this is not a full price estimate. Count both attempts when comparing overhead.

## Hosted service

Each row covers four independent journeys. The web Reader and iOS simulator each received Chrome hybrid and Firefox screenshot inputs via the debug CMLA trigger. Each pair shares one harness report ID. The [replay guide](../journeys/replay/README.md) explains how to inspect a run. Acquisition IDs refer to the [recorded inputs](../comparison/acquisition.json). Answer hashes cover exact UTF-8 bytes.

| Service | Initial complete | Revision complete | Solution calls | What changed |
| --- | ---: | ---: | ---: | --- |
| dad78ad07 | 4/4 | 2/4 | 16 | Initial typed models |
| 791df60e1 | 4/4 | 2/4 | 16 | Start solving before classification, publish only a confirmed revision |
| 7cf4193f1 | 2/4 | 0/4 | 16 | Targeted design instructions and a smaller fallback input |

Overlapping work moved hosted web revision starts to 149 and 175 ms. First output took 22.936 and 23.005 seconds. Both web revisions passed five isolated code checks apiece. Chrome still misstated how module loading is selected. An options object alone does not select module mode. Both simulator revisions timed out in fresh inference. Chrome returned no text and Firefox returned 628 bytes. There is no evidence here of a platform effect.

Of six failures in the last group, three returned no text. Three included code and lost later sections. Two ended halfway through the cost section. One also imported str from typing. Preserve all six failures. A shorter fallback did not demonstrate a reliability improvement. These samples do not isolate model variability or establish causality.

## Local API experiments

Each trial used Chrome hybrid then Firefox screenshot, with two presses per browser. These probes have no Reader recording.

| Trial pair | Completed | Solution calls | Observation |
| --- | ---: | ---: | --- |
| preflight1/2 | 3/4 | 7 | The Chrome revision returned a dictionary instead of the requested model |
| complement1/2 | 2/4 | 8 | Keep all evidence in the primary. Give the backup extracted requirements, AX and the newest image when prior facts exist |
| diverse1/2 | 3/4 | 8 | A different provider won a routing call and none of four solution races |

The last two pairs used a local development build before the final prompt wording in 7cf4193f1. One observed request went from two image data URIs totaling 999,524 characters to one with 456,890. The hosted provider configuration stayed unchanged. The local alternate was restored. With only two cases per configuration, there is no basis to increase fan-out.

## Separate execution checks

A standalone interpreter needs names that a coding site may inject. Using the service's actual repair functions, three retained snippets passed 14 isolated checks after previously failing at import or definition time. The checks share inputs and are not independent success-rate samples.

| Snippet by SHA-256 | Checks | Repair |
| --- | ---: | --- |
| 21e3dcac23110f155e198302ccaaa23eca07aac5f95a2edece4f5fe25454a530 | 4/4 | Defer unresolved Word Break typing annotations |
| ce7ffb65c9d2a691b3bff45ccf857c675cd59de350494a08da7356325b9f8eb8 | 4/4 | Defer unresolved Right Side View typing annotations |
| 6cb6e81afaf2690e6d2db538e1dd92dce024e025ea55611542f3286b90ad9012 | 6/6 | Give each parent a fresh options object |

The Python checks ran in a network-disabled, read-only Docker container as an unprivileged user. The repairs do not prove later generated programs correct. In particular a fresh Right Side View answer omitted deque and visited left children first while taking the first value per level.

## Fresh Python check on d4da8836f

The [12 submission records](signatures.json) match the original recorded case and press by prior tag. The exported web Reader used local RCA for Chrome hybrid and Firefox AX, and hosted RCA for the other four pairs. A green harness verdict means the interaction ran. Score the program separately on four small cases and one larger input. Count replayed answers for how often a learner sees a correct result, and only once when comparing unique programs.

| Problem | AX | Screenshot | Hybrid |
| --- | --- | --- | --- |
| Word Break on Chrome | Pass, repeated | Timeout, pass | Pass, repeated |
| Right Side View on Firefox | Missing deque, repeated | Pass, pass | Pass, pass |

Four of six initial answers and five of six latest answers passed. Word Break used a 300-character input ending in an unmatchable letter with 20 overlapping prefixes. Right Side View used a 100-node tree. These checks cover correctness and a larger example, without proving asymptotic complexity. The screenshot failure was a timeout on initial generation. The AX failure was an execution error compounded by incorrect traversal order.
