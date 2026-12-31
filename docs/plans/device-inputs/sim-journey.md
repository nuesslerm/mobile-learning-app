# Reader input journey on an iPhone 14 Pro simulator

[Recording](sim-journey.mp4) · [Receipts and answer digests](sim-journey.json) · [Shared Lua](reader.lua) · [Fixture manifest](inputs/manifest.json)

This is a live integration run on a landscape iPhone 14 Pro simulator with iOS 27, Expo Go 58.0.7, a local development bundle, and separate authenticated Reader and chat connections. The commit containing this report is the tested revision. The device lab supplied audio, camera, photo library and clipboard input at the app's input boundary. The desktop sender used real PNG files. The app saved, encoded and sent the captures. The Mac RCA service used ffmpeg, Whisper.cpp base.en, and MiniMax M3.1 Flash and M3 through the connected executor. No transcript or answer was supplied.

## Results

The receipt indices below are zero-based. Each base capture was accepted once. Related optimization attempts are separate from base capture counts. One ordered picker result contained two PNGs. The eight public fixture receipts exclude three private clipboard uses for the Reader address, Reader invitation and chat invitation. All used public files and both clipboard texts matched the identities in the manifest. Each original image fetched through `problem.source` matched the expected file byte for byte.

| Rows | User action | Observed result |
| --- | --- | --- |
| 0–1 | New problem with Camera, then a spoken Follow-up | RCA read the BFS problem. Whisper returned “Why do we need a queue?” once. Switching approaches while the response was pending and reopening after acknowledgement left one saved answer on the original thread. |
| 2–4 | Photograph a question on the earlier answer, dictate a constraint, then choose New question | The photograph branched at row 0. The spoken constraint added 100,000 vertices to the same question. The clipboard question about memory branched from revision 3. Row 1 remained readable. |
| 5–8 | Desktop shortcut alone, then after Screenshot under each action | Selection and answer IDs stayed identical across each hint. Resending the baseline PNG returned the current receipt. A distinct file then revised the same graph question in each case. |
| 9 | Explicit desktop target | The override revised the photographed question while Reader stayed on the graph. |
| 10–12 | Queue two images offline, select two photos for a new problem, reconnect | The two pages formed one Two Sum question in the original order. Queue depth went from 1 to 2 to 0. The disconnected sender retained the graph target and delivered both files in order. The selected Two Sum question stayed active. |
| 13–14 | Paste text, then an image | Both constraints revised Two Sum. Its saved sources contained both original pages, the duplicate-number condition and the negative-integer image. |

The five questions in two problems yielded four threads. The ordinary chat read API returned the exact assistant text of the latest root and preserved queue answer, both fork paths including their respective parent revisions, and the final Two Sum revision. The receipts identify each match by row. Generated wording can differ across clean runs.

## Reproduction

Use an empty RCA state with a connected executor, a working Git project for ordinary chat, and a fresh device profile. Prepare [the service](verification.md) and enable both device lab build flags in [the simulator setup](sim-inputs.md). Use one private fixture session across all phases and mint new one-use launch codes on relaunch. Keep the fixture credentials and all pairing URLs out of reports.

Run `reader.lua` with the harness's normal test command. Set `APP_URL` to the Reader route, `inputs` to the absolute path of this directory's `inputs` folder, and `out` to a private screenshot directory. Set `stage` for each phase. Record the harness runs separately so credentials and external desktop operations stay outside Lua.

1. Queue the RCA origin and an unused Reader invitation as two private clipboard items. Run `graph`, then `speech`. Check the first two base captures before and after the Reader relaunch.
2. Queue one private chat invitation as a clipboard item. Set `chat` to its occurrence ID and run the `chat` stage. Read the bounded chat projection for the saved thread. Run `camera`, `constraint` and `branch` in order.
3. Use `wf rca capture` with a paired bearer, a private queue directory and the local socket URL to send `desktop.png`. For each of `new`, `fork` and `continue`, record the selected answer and IDs, run `hint` with `action` set to that value, and compare the new snapshot. Resend `desktop.png`, then the PNG named for the action. Send `override.png` with `--at` targeting row 2.
4. Prime another sender with `--flush` via a local TCP forwarder. Stop the forwarder, submit `offline.png` followed by `later.png`, and run `pages`. Restore the forwarder and flush before running `paste`. Compare the public problem snapshots, image bytes, chat messages and fixture history. End the session.

## Verification details and limits

The recording combines actual simulator excerpts. It shortens waits and holds some screens for reading. The last chat excerpt comes from the clean replay after fixing the missing React list keys on Markdown code blocks. The desktop sender's private connection, queue and override are represented by the public receipt comparisons in the JSON. The video shows the matching Reader interactions.

The first run included four failed harness stages, all retained in the report. An assertion looked for the question in a collapsed history row (`graph2`). Selecting the base and moving to the next question exposed it (`graph2end`). Pair desktop needed a scroll in landscape (`graphChat`). The separately paired chat needed a working Git project on the executor. The working flow is recorded in `chatlive3` and `chatRead`. A temporary Whisper installation disappeared during the run (`graph4`, `retry4`). Rebuilding the pinned executable and restoring base.en allowed Retry to finish with the same 42,130 bytes and one consumed input (`resume4`). No answer was seeded or edited. The queue response had no Example section, which explains the retry indicator on some frames. Its answer text was complete and matched chat.

A clean replay exposed another test assumption. The model offered no alternate approach on this run. The updated speech phase can choose the incoming question when this happens. The first run covers an approach switch during generation. The second exercised the fallback after the original selector timed out. The same saved input was used through the rest of that phase. The replay matched the first run on all 15 parent, revision, question and problem relationships, including the same seven chat message matches. The missing Example in this replay was on the explicit memory question. The stored script consolidates the verified steps, including the recovery selectors. The reports preserve each original run verdict.

Local verification included the RCA service-core unit suite (112), Clippy, TypeScript, lint, mounted Reader flows (22), chat pairing (2) and mobile chat (43). The changed Rust modules passed rustfmt. The package-wide format check found existing differences in 31 other files. Both runs used real inference for the recorded journey. The per-capture model route stayed inside the existing deadline. Physical hardware and permission prompts are outside this run.

`wf test publish` created the local harness bundles identified in the JSON. The optional iOS metrics request returned HTTP 400. The repository hosts the recording, sanitized report and synthetic inputs. Bundle IDs are diagnostic references to local runs.
