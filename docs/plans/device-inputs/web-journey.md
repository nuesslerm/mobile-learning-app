# Reader in Chromium

[Recording](web-journey.mp4) · [Results and hashes](web-journey.json) · [iOS comparison](sim-journey.md) · [Shared Lua](reader.lua) · [Prepared inputs](inputs/manifest.json)

## What ran

This was a recorded browser integration on a local Expo web export. Chromium used the iPhone 15 Pro landscape preset. Device lab supplied synthetic files and clipboard data. The real app saved captures in IndexedDB and authenticated to a local RCA service. Whisper.cpp base.en transcribed the audio. MiniMax M3.1 Flash and M3 generated responses. The normal chat paired separately with T3. The sender used the public desktop capture command. No physical sensors or permission dialogs were tested.

| Public result | iOS simulator | Browser |
| --- | --- | --- |
| Prepared input occurrences in Reader, excluding credentials | 8 | 8 |
| Saved base captures, including desktop | 15 | 15 |
| Problems / questions / threads | 2 / 5 / 4 | 2 / 5 / 4 |
| Pending inputs | 0 | 0 |
| Current answers matched byte for byte within Reader and chat | 7 | 7 |
| Offline queue depth | 1 → 2 → 0 | 1 → 2 → 0 |

Compare the zero-based rows in [the simulator results](sim-journey.json) and the browser results. Both runs used the same Lua and manifest digests. Source order, image and clipboard hashes, parent, previous revision, problem and question agreed on every row. The transcript “Why do we need a queue?” stayed on the graph after a change of approach during delivery and a reload. The photographed question branched. The spoken constraint about 100,000 vertices revised the earlier answer. The later queue answer survived. Generated wording varies between live runs.

On the first desktop capture Chromium was still displaying the original version (row 0), while iOS was at its revision (row 3). RCA extended row 3 in both cases. The Screenshot hint left the displayed version and answer IDs unchanged. Sending identical bytes again returned row 5. The initial checker expected the displayed ID and stopped. The saved version and latest revision legitimately differed. We recorded a tap on **View update**, repeated the hint at the latest revision, then verified all three hints against equivalent selections. Each new screenshot revised the graph once. An explicit override revised the photographed question while Reader stayed on the graph. The two offline captures kept their destinations after opening the ordered Two Sum photos. Both clipboard forms then extended Two Sum.

## Recovery and separation

The ordinary production export contained zero occurrences of all five fixture markers in 13,144,310 JavaScript bytes. A valid invitation left the fixture service unpaired. The enabled export contained all five markers in 15,045,765 bytes. Without an invitation the ordinary controls opened. A bad invitation displayed a pairing failure. After the shared adapter change a fresh iOS production export also excluded all markers and the iOS lab export retained them.

A separate dark-mode session exercised missing microphone input, denial, unavailable camera, cancelled photos, empty text, corrupt image and empty audio. The saved graph remained available. Cancelling one recording consumed it. The next recording completed after 3,416 ms including its configured delay. One tap on Next through the browser CLI exposed the saved two-pointers question during the recovery check. A loopback relay then interrupted the first upload of a new clip and dropped the first acknowledgement after transcription. The two uploads had one digest. The two submissions had one ID and one payload digest. Reopening showed one largest-number transcript and one completed generation. The [queue tests](../../../frontend/mla-tamagui/features/reader/data/__tests__/captureQueue.test.ts) cover the interleaved file save and later image deterministically.

## Reproduction and limits

Use `wf test prepare --web` with both `EXPO_PUBLIC_DEVICE_LAB=1` and `EXPO_PUBLIC_DEVICE_INPUTS=1`, serve the local export and start a fresh session with `wf browser start-device --device reader --screen-size iphone-15-pro --orientation landscape --mute-audio`. Follow the [simulator stage order](sim-journey.md) using `wf browser test docs/plans/device-inputs/reader.lua --reuse-device --device reader` with the same environment arguments and the local web Reader URL. Reuse keeps the tab and its session credentials across recordings. A relaunch loads a new document with a fresh single-use invitation. Use a clean tab and separate RCA state for a new run.

Early runs exposed missing fixture service discovery, unsupported browser relaunch and a missing tracing header on preflight. The results preserve those failures. In the first live comparison the fourth base generation reached the provider deadline while other responses were being generated. The final clean comparison waited for the public subscription to settle between independent stages with a bounded timeout. It retained the in-flight selection change and disconnect, offline captures and successive pastes. All 15 base answers completed once with no missing sections. The public snapshot reported three failed optional alternatives (level 2 on rows 1 and 6, level 1 on row 7). The model attempts reached the 30-second budget on those rows. The comparison covers saved answers and capture paths. It does not claim that every optional approach was available.

The recording combines actual excerpts and stills from the runs. It shortens waits and omits credentials. `wf test publish` posted metrics for all 28 browser bundles, including diagnostic runs. Local checks covered the two harness libraries (93 tests), fixture service (5 flows), authenticated browser socket, build gate and queue (7 tests), mounted Reader (22 tests), TypeScript and lint.
