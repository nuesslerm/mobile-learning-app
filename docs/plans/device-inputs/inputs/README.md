# Replay the recorded inputs

Run this check from the repository root before starting a session.

```sh
shasum -a 256 -c docs/plans/device-inputs/inputs/SHA256SUMS
```

All 29 entries should pass. The checksums cover the actual synthetic inputs, including the shared WAV under `e2e/voice`. The two deliberately invalid PNGs should pass the checksum check and fail image decoding. The terminal paste starts with a space. The four text files preserve the exact clipboard bytes, with no trailing newline.

## Reader on iOS and web

The [original manifest](manifest.json) covers the 16 inputs used in the [simulator](../sim-journey.md) and [browser](../web-journey.md) journeys. Its digest is recorded in both reports. Give [reader.lua](../reader.lua) `--env inputs="$PWD/docs/plans/device-inputs/inputs"`. Use the same files on both platforms. Keep pairing separate and use fresh private invitations.

- For the graph, use `problem.png`, `spoken.m4a`, `photographed.png`, `constraint.m4a` and `explicit.txt`.
- Send `desktop.png` through the desktop shortcut, then `new.png`, `fork.png` and `continue.png` after the corresponding Screenshot hints. Use `override.png` for the explicit destination.
- Queue `offline.png` and `later.png` before opening Two Sum. Select `page1.png` and `page2.png` together in that order. Reconnect, then paste `pasted.txt` and `clipboard.png`.

## Additional cases

| Recorded run | Files to use |
| --- | --- |
| [Initial simulator checks](../sim-inputs.md) | [Setup](setup/) contains the binary search question, palindrome camera image and the two earlier clipboard inputs. Reuse the Two Sum pages above. |
| [Failure and recovery](../sim-recovery.md) | [Recovery](recovery/) contains the original malformed images, cancelled recording, two-pointers question and largest-number retry. The iOS scripts use the iOS sample by default. Choose `invalid-web.png` for the browser case. |
| [Video, LeetCode and terminal](../consumers.md) | [Consumer inputs](consumers/) contains the original MP4, JPEG and terminal paste. LeetCode and the terminal shared [one WAV](../../../../e2e/voice/declare-an-empty-dictionary-called-visited.wav). |

Run from the repository root to use the default paths. `sim-faults.lua`, `sim-replay.lua` and `consumers.lua` also accept the absolute `inputs` directory. The supplied files remove the need to regenerate speech, render images or convert a JPEG. The reports preserve the original script versions and their results. For the [recorded consumer script](https://github.com/nuesslerm/mobile-learning-app/blob/0736321af9d1733051a011f5952e6ad373f9cde5/docs/plans/device-inputs/consumers.lua), the video was generated locally. The current script loads those same bytes from Git.

The fixture service supplies media. The live app still needs its connections to RCA and Chat, and generated answers can vary. Denied permission, unavailable devices, empty input and cancellation are configured by the scenarios. No credentials or generated answers are needed in this folder.
