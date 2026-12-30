# Supply test inputs at the device boundary

The browser has a fake microphone, the Android harness swaps a recorder file, and the iOS simulator driver cannot inject audio. These approaches exercise different paths, and an upload directly to RCA skips the reader's capture controls and offline queue.

In device lab builds, the app's input adapters can take a [device input fixture](../../GLOSSARY.md#device-lab) from a common upload service. Each harness supplies files through the same contract and operates the normal controls. The app knows the contract and has no dependency on the harness driving it. A feature uses the same input interface in both builds.

## Consequences

Use the same Lua scenario and fixtures in the browser, iOS simulator and Android emulator. A production build must exclude the fixture code. Check the built bundles with the device lab flag both enabled and absent.

Tests can cover real storage, upload, transcription, image interpretation and routing with reproducible inputs. Microphone and camera quality, operating system permissions and physical device latency require separate hardware checks.
