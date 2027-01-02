# B4 · Live browser corpus

[Reader results and recordings](results.md) · [Task facts and checks](cases.json) · [Capture traces and asset digests](acquisition.json) · [Offline tests](cases.test.mts) · [Six-case pilot](../comparison/README.md)

All **30 Chrome cases** ran on live sites. Eight use LeetCode, five use CSES, five use public Google Docs proposals and twelve use original exercises in the live TypeScript Playground. The Playground has a real editor, compiled output, toolbars and cookie banner. These twelve cases use authored problems. The other eighteen use third-party content. The [six matched pages](../comparison/local.md) are separate local controls and contribute zero cases.

Firefox includes the six pilot exercises and four extra live cases. The pilot differed on grid screenshot correctness, design-note deduplication, a breaker hybrid follow-up and a cache AX follow-up. The additions cover a diagram, a focus-navigation note, an asynchronous feature and a pagination bug. The paired outcomes include model variation. A different score alone cannot identify a browser defect.

## Reconstructing the views

Use [the pilot instructions](../README.md) for the first six exercises and open the exact URLs in [the expansion manifest](cases.json) for the rest. The two views must show the facts in order. Keep the text of the rubric, checks and solutions outside the editor. For third-party pages the manifest includes reconstruction facts and the captured content stays private. Google Docs entries include the public pages linking to each proposal. Do not edit the proposals.

1. Use a clean test profile with Chrome 159.0.8154.113 or Firefox 162.0.2 on macOS 27.2.1. Set a 1512 × 950 point outer window on the 2× built-in display. The source images are 3024 × 1900. Bounds in the manifest use global coordinates. When an external display became primary, the laptop origin moved to (307, 1296). The recorder continued to require the entire window inside the built-in display.
2. Use 100% zoom. For Merge Intervals include the partial C++ line `sort(intervals.begin(), intervals.end());` before the first timed read. For Dice Combinations leave the second view unchanged. For the other cases scroll the statement or editor pane using the per-browser `scroll` triple of x, y and vertical delta. Check the visible facts since sites can change. Four sequences have separate first and second recordings because the first scroll could not be verified automatically. Both reads used the same window and document.
3. At each view measure document AX, the single-window image and parallel hybrid with a 1000 ms budget. Use a different capture ID per press. The order was AX, image, hybrid for the first view and image, hybrid, AX for the second. The pilot includes [additional rotation and deadline controls](../comparison/README.md). Copy the measured inputs into separate conversations per mode, first as a new problem and then as a continuation of its first receipt. Additional facts belong to the same question. A repeated observation should retain the original receipt.
4. Run `node --test docs/plans/rca-reader/captures/expanded/cases.test.mts` on Node 22.22. The tests verify case counts, measured inputs, asset hashes, native dimensions and positive and negative programming controls. Only reviewed local fixture code runs here. Candidate answers need isolation.

## Acquisition

| Mode | Complete inputs | Median to readiness | Slowest |
| --- | ---: | ---: | ---: |
| AX | 56/56 | 57.9 ms | 191.4 ms |
| Screenshot | 56/56 | 223.5 ms | 1043.7 ms |
| Hybrid | 56/56 both | 158.7 ms | 422.0 ms |

The slowest screenshot spent 744 ms capturing and the remainder preparing the request. The hybrid deadline applies to acquiring usable inputs. These timings end before submission. The fixed capture order can warm the image path. Fourteen of 28 pairs had byte-identical AX before and after the second action, including Firefox focus navigation where the image gained a diagram.

The `set` array contains 28 pairs, 24 new Chrome cases and four additional Firefox cases. The `preflight` array preserves five more Chrome pairs from the first measurement build after the display change. That build omitted internal trace events. Those 30 submissions have an elapsed time through writing the request (`us.written`) and no channel timings. They are excluded from rankings. Reacquisition restored the debug trace before measuring all three modes. No inference settings changed. Neither the preflight nor the comparison exercises the installed shortcut.

## Permitted assets

The capture manifest links the original PNG and AX files by SHA-256. Identical bytes share one file. Each recording below shows the source browser. Reader results use separate recordings. The starter problems are intended for a 30–60 minute implementation, debugging or test-writing exercise.

| Problem | Task | Chrome | Firefox |
| --- | --- | --- | --- |
| [Join concurrent requests](problems/join.ts.txt) | Feature | [Views](recordings/chrome-join.mp4) | [Views](recordings/firefox-join.mp4) |
| [Token bucket](problems/bucket.ts.txt) | Feature | [Views](recordings/chrome-bucket.mp4) | — |
| [Build waves](problems/plan.ts.txt) | Feature | [Views](recordings/chrome-plan.mp4) | — |
| [Pagination](problems/page.ts.txt) | Debug | [Views](recordings/chrome-page.mp4) | [Views](recordings/firefox-page.mp4) |
| [Discounts](problems/cart.ts.txt) | Debug | [Views](recordings/chrome-cart.mp4) | — |
| [Worker pool](problems/pool.ts.txt) | Debug | [Before](recordings/chrome-pool-first.mp4) · [After](recordings/chrome-pool.mp4) | — |
| [Request retries](problems/retry.ts.txt) | Write tests | [Views](recordings/chrome-retry.mp4) | — |
| [Account balances](problems/ledger.ts.txt) | Write tests | [Views](recordings/chrome-ledger.mp4) | — |
| [Chunked records](problems/chunks.ts.txt) | Write tests | [Views](recordings/chrome-chunks.mp4) | — |

The checks accept nine reference solutions and reject six original implementations and fourteen single-defect variants. The three debugging controls reproduce a duplicated tied cursor, a lost quantity and a double claim of job zero. For test writing, the variants exercise error handling, ordering and lazy consumption. The checks for the line reader run independently of its starter smoke test so the supplied assertion cannot take credit for killing a mutation.
