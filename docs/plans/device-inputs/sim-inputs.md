# Reader device inputs on iOS

[Simulator recording](sim-inputs.mp4) · [Run IDs, input receipts and saved answers](sim-inputs.json) · [Launch instructions](../../reference/wf-cli.md#wf-fixtures)

On December 30 UTC, `wf ios test` drove the ordinary reader in landscape on an iPhone 14 Pro simulator running iOS 27 and Expo Go 58.0.7. The test build received a temporary loopback invitation. The reader authenticated separately with the local RCA service. Only device input was substituted. The app saved files, submitted them over its authenticated socket and read the results. Whisper.cpp base.en transcribed the recording. The MiniMax M3.1 Flash and M3 models ran through RCA. This is a simulator integration run, with no physical hardware or OS permission claims.

## What the recording shows

| Chapter | Observed result |
|---|---|
| Launch | With both build flags enabled but no invitation, Photo library opened the native Photos picker. A malformed invitation blocked the reader. A fresh invitation paired without a login screen. The Screenshot guidance consumed nothing. Camera without an input produced a diagnostic. |
| Audio | A synthesized binary search question played at 1.5×. The runner waited for completion before Stop. The first generation exceeded its deadline. After repairing the executor's model catalog, tapping Retry produced the solution from the saved transcript. There was one completed microphone receipt and generation 2 of the same answer. |
| Camera | The shutter delivered an image after a requested 1,700 ms delay. RCA read the palindrome problem, generated the solution and retained the original image in Sources. |
| Photos | One picker result supplied two ordered pages. The first contained the task, the second the target and uniqueness requirement. Both appeared in the generated problem description. Sources lists the newest page first. |
| Clipboard | Two ordinary pastes supplied text about duplicates and an image of additional constraints. The public RCA snapshot retained each on the selected Two Sum parent. Neither paste touched the system clipboard. |

These are excerpts from several simulator runs with waits shortened, some segments accelerated and final frames held for reading. The multi-photo excerpt ends before a script tried opening Sources from the wrong toolbar. The next run inspected the saved selection and exercised both pastes. The recording includes the first generation failure and recovery. The final build also consolidated the capture notices and changed the shared image heading from Screenshot to Image. A bad image accepted during development was excluded from these success cases. The fix rejects zero pixel dimensions before delivery. The subsequent clean camera case used a fresh problem.

The report lists the relevant receipts only. Connection inputs and their hashes are omitted. For each saved image, the verifier matched the app's digest of the Base64 text in `problem.get` to the prepared file and compared the digest of its raw bytes with the receipt. The clipboard text matched directly. Answer digests cover the stored structured text. The linked report and recording ship with the tested source. `wf test publish` created the run bundles. The separate dashboard row endpoint returned HTTP 400 for iOS. The run IDs identify the local bundles.

## Build and regression checks

The same `expo export --platform ios --no-bytecode` command produced both JS exports. The ordinary production export contained 14,309,201 bytes. All five strings below were absent. Enabling both flags produced 16,144,861 bytes and included every marker. A launch code has no handler in the ordinary build.

| String | Enabled occurrences |
|---|---:|
| `__device_inputs_v1__` | 1 |
| `device_lab.inputs_paired` | 1 |
| `Device input pairing failed` | 1 |
| `wfInput` | 4 |
| `Missing device input for ` | 1 |

The build test covers all four flag combinations. The capture queue tests use controlled file operations and a socket double. The three mounted reader suites passed 9 progressive, 4 problem and 9 navigation cases. Only the simulator exercises the real model and file paths above.
