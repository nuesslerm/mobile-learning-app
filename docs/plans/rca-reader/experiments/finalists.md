# Hybrid finalists

[Screen](screen.md) · [52 generations and 4 visual assessments](finalists.json) · [Browser](E2-browser.mp4) · [iOS](E2-ios.mp4) · [Recheck](E2.cast)

Keep the incumbent. Sol low is the stronger correctness candidate on this sample. Sonnet medium reaches code sooner. Both need a better explanation of the two ways to construct a shared worker.

|Model and step|Correct|95% Wilson interval|Median code available|Median finish|p95 finish|By 30 s|
|---|---:|---:|---:|---:|---:|---:|
|Sonnet medium, first|7/8|53–98%|4.87 s|10.22 s|12.22 s|8/8|
|Sol low, first|8/8|68–100%|11.24 s|18.15 s|30.49 s|7/8|
|Sonnet medium, revision|3/4|30–95%|9.86 s|15.12 s|19.16 s|4/4|
|Sol low, revision|4/4|51–100%|11.70 s|18.86 s|29.51 s|4/4|

Each first row includes four screen generations and one new generation per task. Each revision uses its own original answer and both captures. The four tasks repeat across rows. The intervals are descriptive and p95 is the observed maximum in these groups. Timings are local RCA observations. Replays use saved complete answers and cannot measure live paint latency.

- All 52 generations finished and had valid Reader structure after formatting. 42/44 initial answers and 7/8 revisions passed. Sonnet failed the required Solution interface twice on Water despite correct algorithm vectors. Sol changed code unnecessarily on repeated Water context.
- Sonnet's Workers revision kept the new option but lost the explicit import requirement under the conservative check. It still mentions modules. Both revised diagrams omit the older name-string alternative.
- Each finalist's compact and expanded Workers screens went to the other family at low effort. Only the first Sonnet screen passed the full rubric. The other 48 answers are unjudged for beginner quality. One judge also saw a replay source error. Its result stays recorded. No further judge calls were spent after correcting the source index.
- Total including two vision calls was 54/60. Claude used 21 calls and reported 400,363 tokens. Codex used 33 and reported 1,203,248. Usage windows lack reliable per-call charges. Stop here because another isolated example cannot resolve the shared diagram defect.

## Reproduce

After the initial screen, run `wf rca experiment screen <study> finalists` once. Use `wf rca experiment results <study>` to score again locally. For each completed receipt use `wf rca experiment replay <study> <receipt> <new-home>` to build an isolated local RCA snapshot. Run the normal debug service with this HOME and RCA_STATE_DIR on loopback. Keep its credentials and captures private.

Use [answer.lua](answer.lua) with a fresh Reader and a fixture clipboard queue containing the service address and single-use invite. Set APP_URL and out. The browser clip shows Sonnet then Sol, initial then revised. For a paired simulator preserve device bearers and replace the initial snapshot with its revision on the same endpoint. [revision.lua](revision.lua) accepts the revision receipt. The first attempt waited for new text while Reader was holding the first answer. The recording joins the first answer, View update and a revised replay with both images indexed by problem. Sources showed two captures. This fixture stores screenshots without a second copy of AX in the Reader journal. Native model receipts retain the hybrid inputs. Pairing and raw source screens stay private.

Use `wf rca experiment review <study> <revision> <frames>` only for planned vision calls. The four frame hashes pin the compact and expanded screenshots for both receipts. Reuse those exact files when resuming.
