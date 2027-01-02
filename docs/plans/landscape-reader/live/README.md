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

The final correction arrived about 1.65 s into the burst. The base finished at 12.349 s and its two improvements at 15.548 s and 20.855 s. A superseded response completed at 30.769 s without replacing the correction. The authenticated chat and reader returned identical answer text for the count-pairs question. The next checks use a rebuilt RCA service and full MLA on the same simulator.

## Pairing and nested History

| Recording | What to check | wf run |
| --- | --- | --- |
| [Pairing](pairing.mp4) | Re-pair with Q4 open and return to it. The two clips omit fetching the short-lived invitation. | run-59a6cf1dfb59714e, run-3d1846538e20a05b |
| [Solution preference](preferences.mp4) | Pick the frequency table on Q4, go back to Q3, advance to Q4 and relaunch. Check both the highlighted solution and History selection. | run-420067aef75394bf |
| [Open a nested follow-up](forkOpen.mp4) | The single unread badge leads to Q5 on the optimized Q4 fork. | run-77f6a163a87cbb26 |
| [Focus and chat](nested.mp4) | Focus Q5, return to its optimized parent and advance, check Sources and open the nested conversation in chat. | run-2ddad951a3756a1f |

Compared authenticated problem.get with orchestration.getThread on the same device service. The optimized parent and nested reply matched exactly (1,922 and 1,340 characters). The first chat message listed fixture, extra and constraint in order, followed by the four text questions on their own turns. The native chat accessibility tree also exposed all three screenshot references. An unavailable optional higher level on the nested question did not hide the requested frequency-table answer.
