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

## January 1 · Does the backup rescue a stalled answer?

[44 further submissions](design-results.json) cover the same two Workers views. The browser column identifies the capture. Chrome used hybrid, Firefox used screenshots. Hosted pairs used a headless web Reader and an iPhone 17 simulator. Local API probes used the debug sender without a Reader. Each pair starts a new problem and adds one view. No manual retry counts toward completion.

| Trial | Service | Target | First complete | Revised complete |
| --- | --- | --- | ---: | ---: |
| recover | 195682d89 | Both Readers | 2/4 | 2/4 |
| diagram | 55d15f1cc | Both Readers | 4/4 | 4/4 |
| originals | 944ccfde4 | Local Firefox | 1/1 | 0/1 |
| identity | 84fa5dfb7 | Both Readers | 2/4 | 0/4 |
| kimi | 84fa5dfb7 | Local Chrome | 0/1 | 0/1 |
| clearclock | 5d585b8c8 | Local both browsers | 2/2 | 0/2 |
| deepflash | 5d585b8c8 | Local both browsers | 1/2 | 1/2 |
| confirmed | 5d585b8c8 | Both Readers | 3/4 | 0/4 |

### The deadline

The backup timer was created at acceptance but began counting only after the routing decision. The [clock change](https://github.com/nuesslerm/mobile-learning-app/commit/5d585b8c8) subtracts time already spent before starting that timer. The draft stays private until the route is known. A repeat or a different request discards it. The original 30 second limit still applies.

| Reader and capture | Earlier wait after routing | New wait | New report |
| --- | ---: | ---: | --- |
| Web Chrome | 4,888 ms | 62 ms | run-23828727c5dad1fc |
| Web Firefox | 4,972 ms | 110 ms | run-6afc02bc76d5a4f0 |
| iOS Chrome | 4,780 ms | 92 ms | run-51c2c4d8c9811d4e |
| iOS Firefox | 4,950 ms | 58 ms | run-fe9329b378ec7f05 |

Subtract the finished route's end_ms from the second solution's start_ms. Use the same submission clock throughout. Routing logs use the parent receipt. The solution uses the new receipt. All four revisions still failed. The timing improvement alone did not recover an answer.

### What the learner received

Of 44 submissions, 22 completed, 14 produced no text and eight ended with text but a failed status. All 44 launched a second solver. None of those backups produced text before cancellation or timeout. This includes 38 M3, two Kimi and four DeepSeek attempts. The alternate providers have too few observations to rank. There were 89 solution attempts including one repair. Only 23 supplied a price, totaling $0.045228. Of 40 routing calls, 22 supplied prices totaling $0.016966. These are partial amounts. Optional algorithm variants are excluded.

The diagram trial completed every stream. Chrome web still named the wrong class in its takeaway. Firefox web missed two defaults and a constructor option. Both iOS screenshots showed the previous answer behind View update. Since f3f15c649 the harness requires the received ID in the visible pane before reviewing a complete answer. A false receiptCheck includes uninstrumented runs, API probes and failures.

For the confirmed trial, web Chrome preserved the first design at timeout but still offered Retry. Its second answer lacked a Literal import and the repair returned no text. Web Firefox returned a working revision, then timed out while transcribing Sources. Both simulator revisions had no output. The code check runs only a closed Python fence under Code in an isolated container without network access. The nine checks cover three defaults, explicit module selection, two constructor forms, a named instance and both sets of permitted values. An execution error fails the candidate. A partial response that passes those checks still counts as a failed stream.

Keep the primary and one bounded backup. Do not spend a third request on the same input. Preserve verified work, prioritize code before transcription and separate model completion, usable sections, revision visibility and semantic checks.

## January 1 · Does the second call return a better model?

[Per-press observations](attempts.json) cover only the Workers proposal. Each pair starts once and adds a different page once. The second page supplies the defaults and overloads that the first page omits. First-press completion therefore cannot establish coverage of the full contract. A repeated receipt is not a revision. The original [44 submissions](design-results.json) remain separate.

In the first hosted group (appendlive and appendios), 7/8 submissions finished and all four revisions passed the nine sandbox checks. In scopedlive, 8/8 finished but only one revision passed all nine. Both groups used Chrome hybrid and Firefox screenshots on web and iPhone. Median time to the first nonempty model text among submissions with text fell from 19.5 s (7) to 9.4 s (8). This measures the earliest candidate, including candidates that lost. It does not measure paint, time to valid code or a population median. These are small sequential probes. The model setting, prompt and heading handling changed together.

### What the extra call can change

- The primary gets the ordered captures. When prior requirements are available the backup gets those requirements and the latest image plus accessibility text. Original-resolution detail alone did not recover both revisions.
- Before a fast design backup replaces the primary, check the question and closed Python fence, typed relationships and repeated settings. Check the backup independently from the primary. Keep partial explanations on timeout and distinguish them from successful completions. A repair can consult the source assets directly.
- A lost capture cannot be fixed by another solver after routing. In retained, Chrome classified a scrolled proposal as the old page. The draft stopped. In pagechange the revision included both captures. A separate forced-repeat regression reproduces the misclassification deterministically. It keeps an unchanged page with a toolbar update deduplicated.
- A model that finishes can still miss a requirement. The hosted Chrome settinglive program passed a keyword to a class that did not declare it. Execution raised TypeError. In connected both programs passed the original checks yet repeated a setting, once with conflicting values in the example.

### Reading the results

One row per press includes acquisition ID, service revision or experimental suffix, answer and code hashes where available, model attempts, route calls and the local replay ID for a device run. Model times start at capture acceptance. The elapsed time also includes driver and transport work. A provider can be active without sending text. A null measurement is unknown. A cancelled call can cost money even if no cost was reported. A receipt check ties the visible revision to the accepted answer ID. It does not judge the explanation. The local API rows have no Reader recording. For a hosted run open the local replay page at the row's run anchor. Raw requests, source images, generated text and credentials stay out of this dataset.

The nine checks after the second press exercise default loading, default name, default credentials, explicit module mode, the options record, legacy string support, an example call, credentials choices and worker types. An execution or discovery failure counts against the whole revision. The independent structure check flags unused typed records and identical defaulted Literal fields in more than one place. A declared constructor example is tracked separately. Manual review remains necessary for meaning, correct field ownership and clarity.

| Trial | First completed | Revised | First text median (s) | All nine checks | No duplicate setting or unused record¹ |
| --- | ---: | ---: | ---: | ---: | ---: |
| compact | 1/2 | 2/2 | 24.9 | 1/2 | 1/2 |
| append | 2/2 | 0/2 | 14.6 | 0/2 | 0/2 |
| fastback | 2/2 | 2/2 | 18.4 | 2/2 | 2/2 |
| attempts | 0/1 | 0/1 | — | 0/1 | 0/1 |
| observed | 2/2 | 0/2 | 20.4 | 0/2 | 0/2 |
| appendlive | 2/2 | 2/2 | 20.5 | 2/2 | 2/2 |
| direct | 2/2 | 2/2 | 9.1 | 0/2 | 0/2 |
| contract | 2/2 | 2/2 | 8.9 | 2/2 | 2/2 |
| appendios | 1/2 | 2/2 | 13.8 | 2/2 | 2/2 |
| scoped | 2/2 | 2/2 | 10.9 | 0/2 | 0/2 |
| resolution | 2/2 | 2/2 | 13.4 | 1/2 | 1/2 |
| scopedlive | 4/4 | 4/4 | 9.4 | 1/4 | 1/4 |
| connected | 2/2 | 2/2 | 11.3 | 2/2 | 0/2 |
| setting | 0/2 | 2/2 | 13.7 | 2/2 | 2/2 |
| validated | 1/2 | 2/2 | 11.6 | 2/2 | 2/2 |
| retained | 2/2 | 0/2 | 11.8 | 0/2 | 0/2 |
| settinglive | 4/4 | 4/4 | 12.2 | 2/4 | 2/4 |
| pagechange | 2/2 | 2/2 | 15.1 | 2/2 | 2/2 |
| callcheck | 2/2 | 2/2 | 12.2 | 1/2 | 1/2 |
| signature | 2/2 | 2/2 | 12.2 | 2/2 | 2/2 |
| signatureproof | 2/2 | 2/2 | 10.6 | 2/2 | 2/2 |

¹ Requires all nine checks first. The first-text median excludes submissions with no text and repeated receipts. Rows include all attempted pairs, including failures. Trials without a hosted run ID used the local service. Compact and append cover the append-only diagram fix. Fastback, attempts and observed cover provider settings, including a rejected model. Direct removed reasoning for the backup, contract tightened the instructions, scoped limited that change to confirmed proposals, and resolution changed image detail. Connected, setting and validated successively checked linked classes, duplicated settings and the presence of a question. Retained also kept partial explanations. These builds are exploratory comparisons, not interchangeable repetitions.

### What survived the checks

Of 45 first presses, 39 completed. Of 45 second presses, 38 delivered a completed revision. One other press returned the old answer. Across those 45 opportunities, 26 passed the nine executable checks. Do not combine these repeated experiments on one design with the independent Python problem set. Of 182 recorded solution attempts including repairs, 11 reached the deadline after showing activity without text. Only 84 reported costs, totalling $0.15070329. The separate 89 routing attempts are excluded from those figures.

The settinglive group ran [d88ee349f](https://github.com/nuesslerm/mobile-learning-app/commit/d88ee349f). Both Reader clients reopened the exact final answer in chat. Web Chrome could not instantiate the generated options class. On iOS Firefox, the diagram showed the options as a field but the code assigned them to a third argument and required a separate name. This broke the two-argument call. The other two passed the original checks. Review the saved runs on the machine that recorded them.

| Capture | Web Reader | iOS simulator |
| --- | --- | --- |
| Chrome hybrid | [Code failed](http://127.0.0.1:8894/rca.html#run-c269d985c525231f) | [Passed](http://127.0.0.1:8894/rca.html#run-124f160d97c68012) |
| Firefox screenshot | [Passed](http://127.0.0.1:8894/rca.html#run-300102fb6a145cda) | [Missing overload](http://127.0.0.1:8894/rca.html#run-7ab3041d0acb8ee4) |

Checking nested constructor arguments (callcheck) stopped the original constructor defect in a unit test. The next local Chrome answer still dropped an overload that it listed in Sources. Asking for a single signature comment before the fields produced four successful local revisions across two separate pairs (signature and signatureproof). One Chrome response still omitted the in-code usage example. Both trials used [bff98d844](https://github.com/nuesslerm/mobile-learning-app/commit/bff98d844). This small local sample does not establish a general success rate.

### Python controls

[18 press records](backup-python.json) cover the algorithm controls. An unconditional fast alternate produced a wrong fare in Firefox. Its next press reused that same answer. With the fast variant limited to proposals, the same AX case passed all four checks and its repeated press retained the correct fare. This comparison alone cannot isolate the effect of randomness.

In the last eight local controls, both Oranges browsers passed all five checks on each press. Flight timed out on both initial presses. Chrome already had runnable code that passed all four cases, but the explanation ended mid-sentence. Firefox had only a partial question. Both follow-ups passed all four cases. Keep both timeouts in the reliability count even though one program was correct. No manual retry was counted as a first-press success.

## January 1 · What did the first screenshot actually establish?

The first view of the Workers proposal shows an example requesting module loading. The second view supplies the declaration and defaults. A model can pass every revision check while turning the first example into a false rule. The [16 paired trials](defaults.json) keep both answer hashes, elapsed time from sender start to settlement, ordered source IDs, completion states, first Python field defaults and the isolated revision checks. Parse the submitted Python with the standard Python AST and record assignments on annotated class fields named type. Count even an explicitly labelled assumption. A fixed value in an example-specific model is a review flag, not proof of a false claim. A missing code block is not a pass.

| Group | Code parsed on first press | First code sets a type default | Revisions passing all nine |
| --- | ---: | ---: | ---: |
| hydrationlive, hosted bff98d844 | 4/4 | 3/4 | 4/4 |
| evidence and evidencecheck, local example wording | 4/4 | 0/4 | 2/4 |
| typenames and typenamescheck, local union check and prompt trial | 4/4 | 2/4 | 3/4 |
| stagedesign and stagedesigncheck, local candidate in this revision | 4/4 | 2/4 | 4/4 |

The local trials repeat Chrome hybrid and Firefox screenshot inputs twice per group. These are small samples on one proposal. The first prompt trial produced an undeclared URL type and omitted defaults on a different revision. The second trial moved an alternative onto the script argument. The candidate checks unknown capitalized types in unions before accepting a fast model and during normal validation. It asks for an example walkthrough when the document gives no default and treats argument positions independently on revision. Both Chrome first answers still assigned a type value. One marked the classic choice as an assumption and the other modeled a fixed module configuration. Keep checking missing evidence independently of code execution.

### Long history on the iPhone

A [Reader change](https://github.com/nuesslerm/mobile-learning-app/commit/46893429f) reduced 225 screenshot requests on subscription to one in a 225-image regression test. The next selection fetched its own image. The hosted history had 652 records before the preceding deployment. A stale Metro bundle exceeded the 30-second display wait. A fresh server contained the change. The first and second receipt checks took 1.38 and 3.06 seconds on [Chrome](http://127.0.0.1:8894/rca.html#run-6691ab46ea005fa9), 1.76 and 8.83 seconds on [Firefox](http://127.0.0.1:8894/rca.html#run-307e64c633896722). These include device lookups after settlement. They cannot establish first paint. Both Simulator and [Chrome web](http://127.0.0.1:8894/rca.html#run-b5b644f2e831f747) and [Firefox web](http://127.0.0.1:8894/rca.html#run-d6a1edbff03bc100) reopened the exact final answer in chat. Separate Simulator metrics posts returned HTTP 400. Raw reports and local replays remain available.

## January 1 · Does the solver use the fields it stored?

[24 local submissions](fares.json) cover the same six pairs before and after the Python prompt and unpacking checks. Both groups use the original capture order, the debug CMLA sender and local RCA. For each press, run the returned Python against the four Flight or five Oranges cases in the isolated checker. Retained answers are marked separately. The baseline uses the design changes in [cbec8302a](https://github.com/nuesslerm/mobile-learning-app/commit/cbec8302a) before the unpacking checks. The table counts only completed, passing submissions.

| Browser, task and mode | Before, first and latest | After, first and latest |
| --- | --- | --- |
| Chrome Flight hybrid | ValueError, retained error | Pass, retained pass |
| Firefox Flight AX | Pass, retained pass | Pass, retained pass |
| Chrome Flight screenshot | Timeout, pass | Pass, pass |
| Chrome Flight AX | Pass, retained pass | Pass, retained pass |
| Chrome Oranges hybrid | Pass, retained pass | Pass, retained pass |
| Firefox Oranges AX | Pass, retained pass | Timeout, timeout |
| Total | 4/6, 5/6 | 5/6, 5/6 |

RCA had recorded a complete answer that read three fields from a two-field adjacency list. The service now checks Python syntax trees for a list of empty lists, a consistent tuple width in append calls and a conflicting loop target in the same scope. Mixed writes, unrecognized uses, slices and starred targets fall outside this check. A mismatch enters the existing repair path within the original time limit. No generated Python runs inside the service. In the new hybrid trial the model itself kept the full edge list. The regression test demonstrates detection independently of the live model result.

The new Firefox Oranges trial stopped inside the loop and the next press stopped after the opening cue. Both remain failures. Four correct Flight first answers in this small sample do not establish that the timeout rate improved.

## January 1 · What if both models have the same delay or input?

The failed Firefox Oranges AX capture left an incomplete answer. Its follow-up included all 198 earlier blocks in the same order and added a consent notice. The earlier solver waited for routing. The service now prepares a private solution while routing a failed AX answer, as it does for screenshots. It publishes only a confirmed revision. A test with 12 seconds of simulated routing failed the 14-second completion bound before the change and passed afterward. A successful AX answer still takes the existing route.

The solver prompt also represents a whole unchanged, same-scope prefix once. New blocks follow the repeat notice. Changed roles, reordered blocks and one-character corrections keep both readings. The store always retains both original documents. The regression test saw the same constraint twice before the change and once afterward.

[Isolated follow-up trials](recovery.json) started with a copy of the exact failed first answer. A real CMLA debug submission supplied the same second capture to each local service. Request size is the number of characters in one solver prompt. All three kept the original 30-second budget.

| Change | Characters | First solver start | Backup start | Executable checks | Complete answer |
| --- | ---: | ---: | ---: | --- | --- |
| Overlap routing | 23,624 | 0 ms | 5,003 ms | No code | No |
| Also remove repeated blocks | 16,130 | 0 ms | 5,003 ms | No code | No |
| Also use fast M3 backup in the experiment | 16,130 | 1 ms | 5,381 ms | 5/5 | No |

The shorter prompt saved 32% of the characters. Neither the overlap nor the shorter prompt alone demonstrated a recovery. One startup control had no executor connection, failed immediately and produced no inference. After checking that the executor attached, the measured requests reached both models. The faster backup ran out of time during pseudocode. It omitted cost, example, takeaway and walkthrough. Keep the existing Python model setting. The separate proposal to move the full task after the code also lost a first screenshot to timeout, then replaced a working partial answer on Firefox with a wrong one. That change was discarded.

## January 1 · Check direction, elapsed time and follow-up classification

[Three trials](routes.json) used the same six original pairs in the local service. Each column gives the first and latest outcome. A retained answer carries forward the same program and checks. Missing receipts and incomplete responses remain failures. The tests execute saved Python in isolation. The two benchmark cases are repeated across modes, so they cannot estimate accuracy for general coding tasks.

| Capture | Overlap and reduced input | Revised instructions | Also validate the routing decision |
| --- | --- | --- | --- |
| Chrome Flight hybrid | Code passed, incomplete, Pass | Pass, retained | Pass, retained |
| Firefox Flight ax | Pass, retained | Pass, retained | Pass, retained |
| Chrome Flight screenshot | Wrong result, Wrong result | Pass, No code | No code, Pass |
| Chrome Flight ax | Pass, retained | Pass, retained | Pass, retained |
| Chrome Oranges hybrid | Pass, Pass | Pass, Pass | Pass, retained |
| Firefox Oranges ax | Wrong result, retained | Pass, No receipt | Pass, retained |
| Complete and correct, first and latest | 3/6, 4/6 | 6/6, 4/6 | 5/6, 6/6 |

The screenshot solver computed the discounted fare in both directions. The original prompt suggested symmetry. The new prompt distinguishes a search on reversed edges from permission to travel in reverse. The grid solver counted the last queue drain even though no orange changed. It now checks one adjacent target with all sources starting at zero. The first six revised submissions passed. The experiment with the revised prompt still lost a screenshot revision to timeout and the Firefox AX follow-up got no receipt after a completed classification call. The private timing trace does not contain its exact output.

A controlled regression sent a partial REQUEST token followed by “or EVIDENCE”. Previously the fragment won the race and the complete answer failed interpretation. RCA now accepts a single finished label and lets the existing alternate classify an invalid result. A second invalid label leaves the selected answer untouched. Ordinary solution streaming is unchanged. The guard keeps the existing backup limit and shares the original deadline.

## January 1 · Keep earlier constraints on screenshot revisions

The [hosted Flight replay](http://127.0.0.1:8894/rca.html#run-c5344769a1177f5f) on 79de07cd9 solved 4/4 checks on the first press. On the second it changed “unidirectional” to “undirected” and lost the one-way case. Both captured views contained the constraint. The first answer had transcribed it correctly. Only the alternate solver received that extraction as text.

The failing request test now checks the earlier wording reaches both solvers exactly once. On screenshot-only algorithm revisions the primary sees all images and the prior extraction. The alternate sees the latest image and the extraction. Both treat the extraction as fallible and allow explicit corrections. This does not invent information absent from all captures.

Replaying just the second view against a local copy of the exact first answer confirmed “Each flight is unidirectional” in both private requests. Neither returned text by the deadline. The primary started at 1.65 s. The alternate started at 9.34 s after classification. This verifies context delivery only.

Fresh headless local trials on the same inputs, one pair each, no retries:

| Source and mode | First press | Latest after second press |
| --- | --- | --- |
| Chrome Flight screenshot | 3/4, destination search used forward edges | 4/4 |
| Chrome Flight hybrid | No code by deadline | 4/4 |
| Firefox Oranges AX | 5/5 | 5/5 retained |

Only the screenshot revision exercises the new branch. A successful second press does not count as a successful first response. The two Flight failures still matter for one-press reliability.

## January 1 · What starting the alternate earlier changed

A local experiment allowed a private alternate draft as soon as the five-second threshold elapsed when prior extraction and a second screenshot were available. Classification still had to confirm the parent before anything could be published. A controlled test delayed classification to eight seconds. Before the experiment the alternate missed the five-to-six-second assertion. With it, both the timing and unchanged library at seven seconds passed, along with all 156 service tests.

The isolated Flight revision had identical images and earlier wording in both trials. The alternate moved from 9.34 s to 5.00 s. Neither solution returned text. This time both classification attempts also expired and the capture received no receipt. The runtime logged cancellation around 80 s from acceptance, even though the service stopped waiting at 30 s. The four abort and four delete requests timed out. A shared stalled runtime can defeat several concurrent requests. These observations do not establish which component caused the stall. The experimental timer change was removed. No third solver or extended deadline was added.

In the hosted [web case](http://127.0.0.1:8894/rca.html#run-ac57dc3f55b26c1f) on 4b35eeea6, the initial answer copied “Each flight is unidirectional” correctly but appended both directions to the same graph. The one-way fare check failed. The revision scored 4/4 and the saved chat matched all 4,091 characters. Providing text on follow-up can help with ambiguity. It still cannot guarantee first-press correctness.

The [iPhone 17 replay](http://127.0.0.1:8894/rca.html#run-2b81d089c43783c7) on 4b35eeea6 reproduced the same mistake on the first press. Its comment said the route was one-way. The implementation appended both directions to the same graph. The revised program passed 4/4. The stored discussion matched all 3,621 characters. These headless runs used separate submissions, in sequence, with the same original Chrome screenshots. In both of these two-press replays the aggregate score is the **latest** answer. The first and second check results appear separately in the waterfall.

## January 1 · Give the code before the full transcription

[Per-press data](transcription.json) comes from native CMLA fixture submissions to local RCA. The four matched Flight pairs are Chrome AX, hybrid and screenshot plus Firefox AX. Each input ID matches the original acquisition manifest. Each press used a fresh capture ID. The saved program ran against all four cases, including the cheap return ticket that would let an incorrect two-way graph beat the actual fare. A missing explanation or a failed check counts against the first press even if the second succeeds.

| Local Flight trial | Correct and complete first | Latest | Median first code delta on press one | Initial code observed |
| --- | ---: | ---: | ---: | ---: |
| stated, name direction before solving | 2/4 | 3/4 | 26.05 s | 3/4 |
| directcue, move transcription after code | 3/4 | 3/4 | 14.23 s | 4/4 |
| weightedview, preserve weights and check one-way edges | 4/4 | 4/4 | 18.47 s | 4/4 |

Timing starts at sender invocation. The code milestone is the first nonempty Python content seen in the RCA delta stream, before rendering. Null means no matching delta, including retained answers. The first trial timed out twice on screenshots and produced correct but incomplete hybrid output. In directcue the Chrome AX solver stored a price with the forward edge and dropped it from the reverse edge, then attempted to read both as pairs. The follow-up retained that broken program. In weightedview, all four initial answers passed. Three were retained and the screenshot revision also passed. These small trials cannot isolate changes in provider load or establish a production success rate.

The final instructions preserve the price in both graphs. A narrow check uses the parsed Python syntax tree when the generated task explicitly describes a one-way shortest or cheapest route. It flags consecutive mirrored writes of the same price into the same graph within a loop. A controlled provider demonstrated a targeted correction on the same capture. It kept the source, used the original image, and replaced the erroneous code without another press. This is not a general proof of correctness. Separate reverse graphs, conditional writes, genuine two-way tasks, distinct prices and connectivity tasks are controls. Once the 30 seconds expire, there is no time for automatic repair.

The two Oranges controls matter. Chrome hybrid passed both presses in directcue and weightedview. Firefox AX passed both in directcue but fell to 3/5 on the first weightedview submission and retained the error. It initialized time at zero, then incremented it exactly once when no fresh fruit remained. A nearby target taking one minute did not catch that mistake. The revised guidance puts the arrival time on each queued item and asks for a two-step check.

In arrivalview, the final local trial, Firefox AX and Chrome hybrid both passed all five Oranges checks on the first press and retained them on the second. Chrome screenshot Flight still reached the deadline without code on the first press. It produced 4/4 on the second. That is two of three first responses and three of three latest responses. The four-of-four Flight measurement above belongs to the preceding trial. It does not imply reliable one-press answers on the final version.

## January 1 · Catch a broken array read and a suboptimal example

On hosted 7dc1c2598, browser Reader run `run-0926c3f13bd967aa` (Chrome screenshot Flight) reported complete. All four initial checks failed with an undefined `source` array. The implementation also confused link offsets and destination IDs and initialized the minimum to zero. The follow-up passed 4/4. The example charged 7 + floor(5/2) = 9. On that two-leg route the cheaper choice costs floor(7/2) + 5 = 8. Firefox AX Oranges `run-a5ccc671eb60aa79` passed 5/5 twice. Both revised answers matched chat.

A regression for an index read with no binding failed before the change. The syntax check now flags a direct assignment that reads an undeclared array at the loop index. It accepts a possible binding anywhere and declines ambiguous dynamic scopes. On 399 unique completed texts from the saved two-press snapshots the only hit was that initial Flight answer. This is a conservative signal for repair, not a proof of correctness.

The example regression originally returned unknown. RCA can compare both choices locally for a generated two-leg illustration with unambiguous coupon terms and a matching floor calculation. It leaves original examples, other terms and unfamiliar diagrams alone. Replaying the saved text identified both failures. The local correction left only Code invalid. With a scripted provider the example alone used no extra calls across three levels. A second test reproduced sending both sections for repair before fixing the example locally. Now only the broken Code goes back with the original capture and a diagnostic on each level. The same 30 s bound applies. 162 service tests and 142 offline checks passed. These checks do not measure live recovery probability.

## January 1 · Which solver should see the original screenshot?

There were two separate failure paths. On 7dc1c2598 the iPhone run `run-d6d30581f788279f` transcribed “unidirectional” as “bidirectional” and scored 3/4 twice. The code matched the wrong transcription. Firefox AX Oranges `run-1f41d1145df604e0` scored 5/5 twice. On 4128cb653, web `run-6da550c722d66f91` also read “bidirectional” and scored 3/4 twice, while Firefox AX Oranges `run-666076a0f084054f` passed twice. The iPhone and browser chat readbacks on 7dc1c2598 and browser chat on 4128cb653 matched. These are separate generations.

[Local sample records](pixels.json) use the debug sender and real inference without the Reader UI. `couponcheck` ran six pairs with the original preview policy after adding array and example checks. All four Flight pairs had passing initial programs. The screenshot revision timed out with runnable code. Both Oranges pairs had incorrect elapsed times on the first press and retained them on the second. Those six pairs have a different mix of inputs and are not an arm of the image comparison.

For the comparison, use Chrome and Firefox, both Flight and Oranges, screenshot only, and the same two ordered source IDs in each arm. Give exactly one solver the latest original, preserving the existing five-second alternate trigger, 30-second ceiling and preview-only routing. Check image dimensions from the private request bodies, keeping only dimensions and timings here. Calls include base solution, classification and repair. First code is the first nonempty code delta. Settlement includes other levels and client observation. No delays or new inference calls were added.

| Original 3024 × 1900 goes to | First complete and correct | Follow-up complete and correct | All code checks passed | Median first code delta on press one | Base attempts |
| --- | ---: | ---: | ---: | ---: | ---: |
| Backup · pixelcheck | 2/4 | 3/4 | 5/8 | 18.45 s | 25 |
| Primary · originalcheck | 4/4 | 3/4 | 8/8 | 18.02 s | 25 |

The full-size backup was cancelled seven times and timed out once. With the full-size primary, Firefox Flight on the second press passed the four program checks but stopped mid-explanation. Count that as incomplete. Each arm logged 16 base solver attempts, eight routing attempts and one repair. Those counts do not measure provider charges or include optimization levels. The collector partially masked one cancelled backup’s opaque request ID. The unique corresponding private record in the submission window confirmed the dimensions. No bodies or lookup keys are published.

Use the original latest screenshot for the primary when there is no accessibility text. Let the backup use the preview. Keep the existing behavior for hybrid Python, design proposals and routing. The two arms ran in sequence with one sample per pair. This supports a provisional choice and does not establish a speedup or eliminate shared provider outages. The service tests first reproduced the shared preview and then verified both allocations. 162 service and 143 offline tests passed.

## January 1 · Discount written on the arrow

Hosted e3cb926e1 Chrome screenshot Flight `run-7fe814a41a1aeada` and Firefox screenshot Flight `run-d9736b143aff18ec` each passed all four program checks on the initial and revised answers. In the first Chrome diagram the two fares were 4 and 6. The example halved 4, paying 2 + 6 = 8. Halving 6 instead costs 4 + 3 = 7.

The regression failed because only a floor in the equation was recognized. Check the original and paid values on the arrow as well, then correct the diagram and equation together. A local replay over 436 unique completed texts included both known formats. On the Chrome text only the example was flagged. After correction the selected leg, displayed total and validation agreed with no provider call. Original source examples, two discounted arrows, repeated stops and ambiguous mismatches between legs and charges were left alone. All 163 service tests passed.

## January 1 · Compare the route before and after the discount

Hosted iPhone Chrome screenshot Flight on 00e741d97, run `run-0b80a3cc581db611`, passed the four program checks on each press. The first explanation showed two diagrams on separate lines. Original prices 10 and 20 became 5 and 20. The sum of 25 was correct for that choice, but paying 10 and 10 costs only 20. The task spelled out rounding with a floor symbol.

An initially failing regression now compares the original and paid diagrams only for an explicitly generated illustration with the same three distinct cities in the same order. Check that the equation uses the drawn prices. Reject inference about different routes, source examples, changed rounding rules or ambiguous edits. The existing arithmetic repair then produces one labelled arrow change and a matching total. This requires no new provider call.

All 164 service unit tests passed. A separate local check over 446 unique completed drafts found only Example flagged in this answer. Replacing just that section changed the total to 20 and cleared the flag. The earlier floor and inline-arrow regressions also passed. This is a replay of saved text. It does not establish that fresh generations will always choose a correct example.

## January 1 · A fraction in the payment line

Hosted Firefox Flight on iPhone, run `run-489be37ee3b7485e`, had the same prices and the same incorrect choice as Chrome. The first example used a separate Illustration label with a colon, then a typeset floor of a fraction in the payment line. Both programs passed 4/4. The follow-up hit the deadline despite delivering runnable code and is counted as a failure.

Read the label on its own line and check the exact numerator and divisor against the original and paid prices. Different rounding inputs can produce the same number. The new regression rejects those substitutions. It failed before the change. All 165 service unit tests passed after it. In 448 saved texts, the Chrome and Firefox cases both flagged just the example, and both corrections produced 20 without another model call. The other two previously checked formats remained correct.

## January 1 · A call is not a declaration

[Ten Workers pairs](declarations.json) use the same Chrome hybrid and Firefox screenshot inputs. In each, press one shows a call specifying a module. Press two adds a declaration with alternatives, defaults and credential rules. A correct prediction on the first press can still be unsupported by that view.

| Trial | First drafts with an assigned type default | Revisions passing nine checks |
|---|---:|---:|
| Hosted cbec8302a, iPhone and web | 2/4 | 4/4 |
| Local 77d7bc9e7 | 1/2 | 2/2 |
| Local call and declaration instructions, two trials | 0/4 | 4/4 |

For the local comparison use the debug sender, fresh problem IDs and the recorded first and second views. Parse the submitted Python and inspect the type field's assigned value separately from its annotation. Then run the second program in the existing isolated sandbox. Check the original string call, options call, defaults, module selection, field ownership and declared choices. The two candidate trials used 8 real submissions. No extra inference step was added.

Ask for concrete cues and a provisional model built from supplied fields only. An explicit declaration can then establish defaults or alternatives. The revised trials removed early assignments without losing the later checks. Three of the four provisional models still constrained type using a literal. One described the parent as controlling settings held by its child. A successful program check does not establish that the provisional explanation is exact. Review the rendered record names, arrows and responsibilities separately.

## January 1 · What if the primary never answers?

A local fault injection on 20403406a held the primary solution open without sending any text. The one configured alternate still launched after five seconds. In an isolated build it used MiniMax-M3 with reasoning disabled and buffered the entire reply. A complete, structurally valid draft could be returned at the original 30-second cutoff. This deliberately isolates the alternate. It cannot estimate a real recovery rate or time to visible output. The earliest draft time measures internal availability only. No ordinary Reader score includes these trials.

[All 14 first presses](reserve.json) used the original CMLA sources. Match the first step by acquisition ID in comparison or expanded. Use the same isolated program checks as the original case. The four combinations of browser and problem for Flight and Oranges cover eight submissions across the three modes. Six additional Chrome screenshots cover Coins, Dice, Product, Projects, Water and Words.

All 14 drafts passed the format checks by 14.691 seconds. Twelve programs passed all their checks, 52/61 checks overall. Coins read stdin instead of accepting the requested method arguments. Dice counted the initial state twice. A correct Chrome hybrid Flight program still illustrated a cost of 3 instead of the cheaper 2.

### Does a second instruction fix it?

The [six matched Chrome presses](reserve-instructions.json) cover those three defects and three controls. Use the same configuration and append the following to the alternate only.

> Before writing code, infer the interface from the source. A LeetCode problem with named arguments requires a Solution method taking those arguments and returning the answer. Use stdin only for a stated input format. Check the smallest legal input by hand, then the next two. For a recurrence count the initial state once only. For a worked example calculate the cheapest legal result across all choices and use that result in the drawing.

| Identical six inputs | Programs passing every check | Passing individual checks |
| --- | ---: | ---: |
| Standard prompt | 4/6 | 16/25 |
| Additional instruction | 4/6 | 22/25 |

Coins and Dice recovered and Flight illustrated 2. Projects mishandled compatible dates and performed a quadratic search. Oranges added one to a cell value of 2 instead of tracking elapsed minutes. Both had passed before. Each input ran once per arm, so this cannot isolate the effect of randomness.

Keep the standard algorithm alternate. The trial would have let all four distinct faulty programs through. A structural check and an earlier finish do not establish correctness. The original first response still streams, a request may start one backup, and the 30-second server budget remains unchanged.

## January 1 · Keep examples when a declaration spans two pages

[Eight Workers pairs](design-revision.json) use the original Chrome hybrid and Firefox screenshot inputs. The first page shows a constructor call. The next shows the declaration across a page break. The second page has an empty name default below the break. All nine checks exercise the revised Python model in an isolated container. A missing result counts as zero passed.

| Service or trial | Chrome hybrid | Firefox screenshot |
| --- | --- | --- |
| 20403406a web | [9/9](http://127.0.0.1:8894/rca.html#run-d868dfd32f7cea1c) | [7/9](http://127.0.0.1:8894/rca.html#run-39e5e30c3f0fe805) |
| 20403406a iPhone 17 | [9/9](http://127.0.0.1:8894/rca.html#run-1f49b3a0bc6375ea) | [9/9](http://127.0.0.1:8894/rca.html#run-5a8db90d356de494) |
| Original pages, local API | No completed revision | 9/9 |
| Original pages and ownership check, local API | 9/9 | 9/9 |

All four hosted revisions matched the saved text in History and chat. GPT-6 vision reviewed review-1-fullscreen.png and review-2-fullscreen.png on each device. The diagrams identify the options record and the short bullets fit on screen. Chrome iPhone initially described the relationship backwards. Firefox web omitted the name field, so the example with a name could not run. Three of the four initial programs limited the worker type to the single example. Both readers used the same recorded inputs. The simulator reports and videos were saved locally, although the separate iOS metrics upload failed.

The earlier backup saw an extraction and the latest screenshot. The extraction did list the name but omitted the original call. A failing request test now requires both design solvers to retain the earlier images without carrying forward unverified guesses. A revision asks for the whole declaration through its closing brace and checks empty defaults against the original call. This increases the potential image cost on a design backup. Algorithm requests keep the cheaper preview policy.

In the first local trial the Chrome backup repeated the same choices on the options and the owner, joined them with a union and won the race before finishing. It cancelled the primary and then timed out. A regression now exercises the same conflict in either order. The scripted primary survives a bad backup and still loses to a valid fast one. The final real Chrome backup was valid and finished within the same request. The Firefox first draft still inferred two type choices before the declaration. These small trials establish the behavior on this input only.

## January 1 · What if the quota is shared?

[Per-submission records](provider-plans.json) link the same Chrome hybrid and Firefox screenshot inputs to the two views of the Workers notes. Times include capture submission through settlement. An absent second receipt records an attempted follow-up that routing refused. There is no generated code to check in that case.

| Trial | First view | Revision |
| --- | --- | --- |
| f71f75ce6, Chrome [browser](http://127.0.0.1:8894/rca.html#run-5a0c262ca9b07885) and [iPhone](http://127.0.0.1:8894/rca.html#run-86e33cdd7f0deaf5) | Both complete | Both 9/9 |
| f71f75ce6, Firefox [browser](http://127.0.0.1:8894/rca.html#run-6417a6dfd0d1dc52) | Complete | 4/9, all three defaults missing |
| f71f75ce6, Firefox [iPhone](http://127.0.0.1:8894/rca.html#run-7f113942074d0b07) | Deadline | No receipt |
| defaults, Firefox local direct MiniMax | Complete | No receipt |
| defaultsgo, Firefox local OpenCode Go Flash and DeepSeek Flash with provider settings | Deadline | Deadline |
| defaultsgoeffort, Chrome and Firefox local OpenCode Go with adjusted effort | Both complete | Both 9/9 |
| crossplan, Chrome local direct Flash and Go M3 | Complete | 9/9 |
| crossplan, Firefox local direct Flash and Go M3 | Deadline | Deadline |

The three completed hosted pairs matched the saved text in both clients. Firefox browser described defaults in Sources but made every field mandatory. The new design backup copies explicit defaults in the Python header before writing fields. RCA compares those values with the class definitions as Python syntax before permitting the backup to cancel the primary. It never evaluates model output on the server. This catches internal contradictions. It cannot verify values the model omitted entirely. Two tests failed before the fix, including a race against a correct primary.

The local and hosted execution logs both recorded MiniMax token plan error 2056. Both direct models used one plan. Three requests for the local revision reached the deadline without provider activity. A separate account helped with access. On Chrome the independent Go backup delivered usable code on both presses, finishing at 11.51 and 23.78 s. The first page had accessibility text identifying a design document. On Firefox the Go router returned a decision at 11.15 s but the alternate solver only started at 11.52 s and still missed the deadline. The original 30 s limit stays in force.

For the private comparison, Go M3.1 Flash requests low reasoning and Go M3 requests none only as the known design backup. Firefox's second solver completed at 15.92 s and retained even the empty string. Chrome's primary finished at 15.79 s. The first Firefox draft still restricted the type to one observed example. The adjusted trial changed both the backup and effort, so it cannot isolate either effect. Both Go models can still share a billing limit. These measurements do not justify a universal provider switch.

## January 1 · What does another 15 seconds buy?

A grace period helped in three different ways. One solver had no text yet, one was writing the program and one was finishing the explanation. Requiring visible output at 30 seconds would have lost the slowest correct answer.

[Sixteen local CMLA submissions and model timings](completion-window.json) · [Capture IDs](../comparison/acquisition.json). One acceptance clock per press. The 45 s trial ran first and the ordinary 30 s service ran second. Each used the same retained input hashes, fresh IDs and the same two OpenCode Go models (MiniMax M3.1 Flash, then M3). No new tap or third solver at 30 s. The order in both arms was Firefox Workers, Chrome Flight, Firefox Flight and Chrome Workers. Each first view was followed by the second recorded view, even on failure. Browser names identify the source. These are service checks with a socket observer, without a Reader attached.

| Limit | Fresh base by 30 s | Fresh at 30–45 s | Prior result reused | Deadline | Complete observed by 30 s |
| --- | ---: | ---: | ---: | ---: | ---: |
| 30 s | 5 | 0 | 0 | 3 | 4 |
| 45 s | 4 | 3 | 1 | 0 | 5 |

Fresh completion uses the winning provider's finish measured from service acceptance. Observed completion includes upload, notification and waiting for the library to settle. The control Firefox first answer finished at 29.61 s but was observed at 31.16 s. Deadline cleanup emitted the three control stop records at 30.59–30.71 s. The 45 s trial's last fresh completion was observed at 40.34 s. The in-process clock tests stop active generation at 45 s. They cannot bound network or cleanup time.

| Flight Discount | 30 s control | First text in trial | Code section ended | Trial finish |
| --- | --- | ---: | ---: | ---: |
| Chrome hybrid first | No text | 24.27 s | 29.22 s | 30.86 s |
| Chrome hybrid second | Code passed, missing example and explanation | Reused first | — | Route at 8.47 s |
| Firefox screenshot first | Complete | 32.83 s | 38.47 s | 39.45 s |
| Firefox screenshot second | Incomplete program | 25.45 s | 31.52 s | 33.91 s |

Each of the three fresh trial programs passed all four isolated checks. Chrome's repeated receipt is the same program and does not increase the count. The first Chrome stream already contained the example at 30 s. The remaining definitions arrived late. Its discounted 3 becomes 1, plus 1 gives 2. The Firefox illustration halves 7 to 3, then pays 5 and 3 for a total of 11. Its revision uses the supplied example and gives 2. The first illustration still printed raw input. Both executable control programs passed 4/4, including the incomplete answer. The first scoring script also sent Flight to the Workers constructor check without stdin. Its two input errors were evaluator mistakes. Only the Flight checks count here.

Workers completed on time in both arms and both revisions passed 9/9 constructor checks in each. All four initial models narrowed a sample type to a literal enum before seeing a declaration. More time does not establish missing requirements. Separately, on hosted 26cf70888 with the 30 s limit, the Chrome hybrid pair passed on both Readers. Firefox browser stalled twice, while the simulator finished twice. All three completed revisions passed 9/9. See [design delivery](../checkpoints.md#january-1-design-delivery).

The trial recorded 23 base and routing calls versus 24 in the control. Only 11 and 9 respectively reported cost (totals 0.022002 and 0.014838 in provider units). Cancelled work and missing prices prevent a total cost comparison. The samples are small, sequential and subject to provider variation. The 45 s arm itself demonstrates what arrived after the target. Differences between arms do not estimate the expected gain.

For reproduction, use the service source on f647c96c9. In the trial only, use 45 seconds for level-zero solution attempts excluding repairs in both remaining-time calculations in Models::race_when_ready. Subtract time since the original acceptance even after routing. Keep all other timers, including the five-second hedge, at their original values. The test clock recovered a 35-second solution and stopped a stalled pair after 33 more seconds when 12 were spent earlier. Both tests failed on the old limit. The trial passed 170 service tests. The original binary was restored before running the control. The hosted and shipping defaults remain 30 seconds.

## January 1 · A call shows one possible use

[Field types, paired receipts and checks](evidence-kind.json). On both time budgets and in both browsers, the four initial drafts turned an example string into a fixed list. Sometimes the list had only one item. The longer deadline cannot tell us what the first page omits.

The first candidate changed the entire design prompt. In the Firefox screenshot trial, neither solver produced text by the deadline. The next view passed eight of nine checks, missing the old string form. In Chrome hybrid the first page gave two plain strings. The second page generated four bullets in a summary that allows two or three. The model finished at 15.54 s, but the subsequent formatting repair missed the deadline. That pair still counts as a failure.

The second candidate kept the original revision instructions. The first request distinguishes values in sample calls from closed sets in declarations. For a design with only a long bullet summary in error, the service moves the additional bullets to the walkthrough and validates the whole answer before saving. A controlled test observed two calls before the change and one after. It also checks that no rule is lost or duplicated and that the class and diagram remain.

Using the 30 s service, both first views produced required str fields for name and type. Both second views retained the declarations and passed all nine isolated constructor checks. The four local submissions completed. These pairs demonstrate the behavior on recorded inputs. They cannot establish a general success rate.
