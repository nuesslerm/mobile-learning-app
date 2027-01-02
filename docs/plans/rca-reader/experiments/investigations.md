# Reader failure investigations

The January 2 review covered 23 distinct historical answers. There were 21 failed visual reviews and three failed program or design checks. One SharedWorker answer failed both. The new trials use the same captures and model families. Effort and Fast mode sometimes differ. These examples test specific explanations and failure mechanisms. They cannot establish a model ranking or a population pass rate.

## Original findings

Each identifier is the first eight characters of an invocation key. Open **Experiments → Investigations → Original failures** to find the original review and replay by model, capture and step. Original scores remain in the history.

| Problem | Answer | Finding |
| --- | --- | --- |
| Water | 762bd872 | Five inputs passed. A standalone function missed the required Solution method. |
| Water | 984dd2cf | Same interface failure on a second answer. |
| Water | 27912ab3 | No reason for the limiting height or pointer move. Takeaway clipped. |
| Water | 4312fae7 | Index and height labels collided. Instructions moved before counting. |
| Water | e0b309d5 | Comparing end bars did not explain the running bound. Unexplained cost notation. |
| Water | 85f28500 | No picture or definition of the two remembered walls. |
| Water | 3ce14572 | The jump to the total skipped the limiting wall argument and tie case. |
| Water | 5d396c56 | A text illustration and clipped third bullet obscured the invariant. |
| Water | 48e4de9a | Current height and running maximum were conflated. |
| Water | cfd25fec | No visual link between the two maxima and the amount counted. |
| Water | 66b336c0 | The diagram reversed wall labels. The reviewer also claimed zero water. Executing the saved program on both [3,1,2] and [2,1,3] returned one. |
| Water | 976ede88 | Tiny ambiguous blocks left the subtraction unexplained. |
| Water | fafa5d1a | No actual bars or explanation for skipping an end. The earlier layout change alone still failed. |
| Water | 41e88271 | Example omitted the updates. Source text and minimap crowded the answer. The [earlier revision](refinement.md) passed on the updated Reader. |
| Oranges | 8d9577c1 | Unlabeled cells, missing time progression and clipped glossary. |
| Oranges | e8733957 | Skipped minutes and no reason for queue order. |
| Oranges | 55bd8fda | One start failed to illustrate simultaneous spread. |
| Oranges | 61abc9ed | Unexplained queue order and no unreachable case in the formula. |
| Oranges | 847de5eb | Directional prose obscured which orange rots first. |
| Oranges | 831074ac | No picture or explanation of arrival times. |
| Workers | cb5b9c9d | The ownership diagram did not show how a choice enables imports. |
| Workers | 76b5a66f | The diagram dropped the name string and the requirements checker could not confirm imports. |
| Workers | 5e329d23 | The explanation omitted the alternative argument and credential rule. The reported missing-source badge did not recur in the isolated replays. |

## Targeted trials

Water and Oranges each have five executable checks plus a Python interface check. The Workers gate checks four initial and nine follow-up claims in the text. It cannot establish JavaScript runtime behavior. The other model judged the compact and expanded screenshots. The algorithm comparisons included the original teaching controls. The Workers comparisons used the initial and follow-up views together.

| Problem | Model | Answer | Time | First visual review |
| --- | --- | --- | ---: | --- |
| Water | Sonnet | 5ae01d77 | 8.08 s | Passed |
| Oranges | Sonnet | a105a30d | 9.22 s | Passed |
| Oranges | Sol Fast | 1478c009 | 15.33 s | Passed |
| Workers initial | Sonnet | b9882e75 | 17.93 s | Failed. Python classes looked like the source declaration. |
| Workers follow-up | Sonnet | 03aadf87 | 23.17 s | Failed. Default and credential meaning unclear. |
| Workers initial | Sol | dae17ddb | 12.73 s | Failed. The script path was linked to the worker name as an effect. |
| Workers follow-up | Sol | 547ffc18 | 16.51 s | Failed. Name string and options record looked contradictory. |
| API call initial | Sonnet | f1178631 | 6.69 s | Passed |
| API call follow-up | Sonnet | 067831dd | 19.46 s | Passed |
| API call initial | Sol | 75cb6f8f | 12.55 s | Failed. The Python model and JavaScript usage were not connected. |
| API call follow-up | Sol | 7d5739da | 15.37 s | Failed. The reviewer confused the name inside options with a standalone name. |

All eleven answers passed the program or design checks. One Sol response finished but local receipt verification rejected a partially redacted numeric UUID. The original ledger retains that error. A separate local copy recovered the answer from the recorded final event after checking the matching ID suffix, file, model, effort, timestamps and exact response bytes. No generation was repeated. New private replays preserve the matching root UUID only.

## Reproduction

Use an owner-only study with the teaching controls and the recorded hybrid inputs. Run `wf rca experiment investigate <study> plan` to preview, then replace `plan` with `run` to pin the current builder. For each receipt use `wf rca experiment replay` and the [Reader journey](answer.lua). Keep the compact and expanded PNG files under the receipt UUID. Include the matched control frames. Use `judge <frames>` to review.

After a design prompt change, use `investigate <study> design plan`, then `design run` and `design judge <frames>`. The first trial used builder 981e3faa and the design revision used 4916f3bf. The pins intentionally reject changed builders. Use separate frames and `design rerender <frames>` to evaluate a layout change without new model answers. Keep raw requests, private source images and credentials off public hosts.

## Layout review and follow-through

Replaying the four revised Workers answers with the usage guide kept both Sonnet passes. Sol still failed twice. The first reviewer objection about a missing default conflicts with the initial evidence, which shows only a call. A default is only justified after the second capture. The follow-up reviewer missed the cookie explanation in the expanded view but correctly identified the missing definition on the compact diagram.

The later preview defines imports on the first diagram, explicitly says a sample cannot establish defaults and puts the cookie policy in the module row. The expanded example shows how passing the name alone differs from supplying a record. The compact screen keeps the main example together and scrolls to the supporting material. Select **Latest preview** in a replay to see these changes. It has no new vision grade.

Five of seven latest generated answers passed both checks on the independently reviewed frames. The earlier Sol Water layout pass is separate. Neither an ungraded preview nor a passing code check changes an explanation verdict. The results are for the browser device frame. They do not measure native layout, hosted latency or repeated reliability.
