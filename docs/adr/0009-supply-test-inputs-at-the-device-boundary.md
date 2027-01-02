# Supply test inputs at the device boundary

The browser has a fake microphone, the Android harness swaps a recorder file, and the iOS simulator driver cannot inject audio. These approaches exercise different paths, and an upload directly to RCA skips the reader's capture controls and offline queue.

In device lab builds, the app's input adapters can take a [device input fixture](../../GLOSSARY.md#device-lab) from a common upload service. The app knows the contract and has no dependency on the harness driving it. A feature uses the same input interface in both builds.

A separate library prepares, caches and uploads the inputs. It can run independently of a device and its harness. The harness operates the normal device controls and observes their effects. Keeping media generation outside the drivers lets one test use identical files across platforms and lets a developer reproduce it through the service directly.

Expose the library through its own CLI and Lua namespace. A temporary service accepts uploads under a session credential. Isolate parallel runs, expire their sessions and clean up their files. Within a [device lab session](../../GLOSSARY.md#device-lab), missing input must fail explicitly. Falling back to a real microphone, camera, photo library or clipboard could expose private data and make an incomplete test appear to pass. Ordinary use outside a session retains normal device input.

## Consequences

The runner supplies the test build with a service address and a temporary, single-use code at launch. The app redeems the code automatically for access to that run's inputs. The code grants no RCA access. Verify that a second redemption fails and keep credentials out of recordings and reports.

Use the same Lua scenario and fixtures across platforms. Verify the complete reader journey on the iOS simulator before starting browser work. Android emulator work is optional after both pass. Keep the existing Android recorder workaround until its replacement is verified. A production build must exclude the fixture code. Check the built bundles with the device lab flag both enabled and absent.

Preserve start, stop, cancellation, elapsed time and recorder state when supplying prerecorded media. Support accelerated playback for tests that do not measure real time.

Consume one fixture when a capture starts. Cancellation leaves it consumed. An upload retry reuses the saved media. Tests wait for observable events such as consumption or playback completion, with a diagnostic on timeout. Record timestamps and unused inputs. A fixed delay cannot establish that an operation finished.

Tests can cover real storage, upload, transcription, image interpretation and routing with reproducible inputs. Microphone and camera quality, operating system permissions and physical device latency require separate hardware checks.
