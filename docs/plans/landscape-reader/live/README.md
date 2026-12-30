# Live reader and native chat

The commit containing this directory identifies the reader and T3 changes. All runs used the iPhone 14 Pro Simulator in landscape (iOS 27.0, 852 × 393 pt), Expo Go 58.0.7, Expo SDK 58 and minified production-mode Metro on /reader. The capture test used the reader-only build. The native chat handoff used full MLA. The inputs were synthetic and the responses came from the live RCA test service with OpenCode and MiniMax. No pairing credentials are included.

| Recording | What to check | wf run |
| --- | --- | --- |
| [Overlapping captures](intake.mp4) | New problem, extra context and correction to return all pairs. [Sources](sources.png) shows the three distinct captures once each after redelivery. | run-a0d61f831913910c |
| [Interrupted answer](recovery.mp4) | [Keep reading](interruption.png) and [Retry](retry.png) preserve Word Ladder and its source. Code and complexity recovered on the same question. The provider still omitted the example in this attempt. | run-ddc7f2836e1f3027 |
| [Two follow-ups](arrivals.mp4) | Improvements leave 1/1 intact. Watch 1/2 then 1/3 and the unread count without a question change. | run-f71375968f5b412a |
| [New question](question.mp4) | Cancel, reopen and paste a request to count pairs without storing them. [Input comparison](question.png). | run-82a61813ad30af1c |
| [Answer to native chat](chat.mp4) | One unread opens directly at 4/4. [Result](result.png), Sources and direct chat open on that fork, including on first access before listing workspaces. | run-2269a1a5b64e4a53 |

Each paired image has the design on the left and the simulator on the right at equal point scale. Generated wording, line breaks and problem length vary. Paste uses the iOS permission-aware control. The local reports were produced even though the separate metrics upload returned HTTP 400.

The final correction arrived about 1.65 s into the burst. The base finished at 12.349 s and its two improvements at 15.548 s and 20.855 s. A superseded response completed at 30.769 s without replacing the correction. The authenticated chat and reader returned identical answer text for the count-pairs question. Source attribution and re-pairing need separate verification.
