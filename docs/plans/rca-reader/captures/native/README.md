# B1 · Native browser capture baseline

[Installed shortcut recording](installed-chrome-batches.mp4) · [Window and image measurements](report.json) · [Original tasks and answer checks](../pilot.json)

## Installed CMLA

On December 31, 2026 the installed **CMLA 0.1.0 build 1** received ⌃⌥⌘S while the original batching exercise was active in Chrome. A solid test background covered the rest of the desktop. The label outside Chrome identifies the exercise and the shortcut. Watch the upper right for the app's error message.

At 04:44:45 UTC the app logged `TextRecognition.CRImageReaderError error 1`. Its existing path requests the main display and runs Vision before delivery. The clipboard change count stayed the same throughout the 8.04 second observation. The endpoint was unset and AX was off. The error prevented a successful OCR result. The clipboard fallback and delivery to RCA remain unproven. The screen recording shows the error banner. A window probe taken after the clipboard wait was too late to observe it.

The binary hash and log entry are in the report. The video includes the test app, Chrome and CMLA within the usable desktop area. It excludes other apps and the menu bar. Recording setup attempts that failed the window checks sent no shortcut.

## Source images for replay

All **12 sequences** use live websites in native Chrome 159.0.8154.113 and Firefox 162.0.2 on macOS 27.2.1. Each has a statement and a follow-up from the same window. We sized the outer browser window to **1512 × 950 logical points** on the built-in 2× screen. The physical display stayed at its existing 1728 × 1117 point setting. The PNGs are original 3024 × 1900 window captures. Videos are 1512 × 950. The device harness collected these files independently from CMLA. No RCA answers are represented here.

| Exercise | Chrome | Firefox |
| --- | --- | --- |
| breaker | [Initial](chrome/breaker/1.png) · [Follow-up](chrome/breaker/2.png) · [Video](chrome/breaker/sequence.mp4) | [Initial](firefox/breaker/1.png) · [Follow-up](firefox/breaker/2.png) · [Video](firefox/breaker/sequence.mp4) |
| expiry | [Initial](chrome/expiry/1.png) · [Follow-up](chrome/expiry/2.png) · [Video](chrome/expiry/sequence.mp4) | [Initial](firefox/expiry/1.png) · [Follow-up](firefox/expiry/2.png) · [Video](firefox/expiry/sequence.mp4) |
| batches | [Initial](chrome/batches/1.png) · [Follow-up](chrome/batches/2.png) · [Video](chrome/batches/sequence.mp4) | [Initial](firefox/batches/1.png) · [Follow-up](firefox/batches/2.png) · [Video](firefox/batches/sequence.mp4) |

The other three pages in both browsers contain third-party tasks or contributor information. Their originals stay local. Use the [exact links and actions](../README.md) to reconstruct them. Each local sequence has `1.png`, `2.png` and `sequence.mp4` under `.context/tmp/issue143/windows/<browser>/<case>/`. The report records hashes for every image and recording. A new live capture can differ as sites change.

| Case | Visible transition verified in both browsers |
| --- | --- |
| oranges | The live LeetCode grid and timed diagram give way to the disconnected example, empty case and limits. The solution pane remains fixed. |
| flight | The CSES statement and limits are visible first. The follow-up exposes the full sample input and output 2. |
| workers | The document summary and scope give way to the classic constructor, options and credentials across a page break. |
| breaker | The timeout threshold and starter code give way to the review notes, probe and recovery timeline. |
| expiry | The cache implementation gives way to two failures, zero TTL and the replacement read. |
| batches | The generator and its existing assertion give way to a mutation report and iterator constraints. |

## Checks and exclusions

The run started on `ecc2d772e`. The inputs and CMLA sources were unchanged when the shared checkout advanced to `29741dade`. All 25 checks passed with `B1_WINDOWS=.context/tmp/issue143/windows node --test docs/plans/rca-reader/captures/pilot.test.mts`. This includes the 13 corpus and answer controls and 12 image pairs. Each PNG was visually reviewed. Frame comparisons between each PNG and its recording at 0.2 seconds from the start or 0.18 seconds before the end gave structural similarity scores of 0.9859–0.9960. These measure recording fidelity only.

Excluded from replay were the earlier exploratory window sizes, a Chrome attempt where scrolling missed the description, and two Chrome cache takes with clipped or misplaced code. The accepted cache follow-up shows the last statement. The preflight verification page in Chromium did not recur in the ordinary browser sessions.
