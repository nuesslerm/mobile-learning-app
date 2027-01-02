# Sonnet teaching prompt and Sol Fast

[Measurements and reviews](teaching.json) · [Phone dashboard recording](teaching.mp4) · [Navigation test](teaching.lua)

On 2 January 2027, each setting answered the same initial hybrid Water and Oranges captures once. We reversed the order within each pair for Oranges. Median times measure when RCA parsed Python and when the CLI finished. They exclude Reader rendering.

| Model and effort | Answer prompt | Python ready | Complete | Code | Beginner review |
|---|---|---:|---:|---:|---:|
| Sonnet 5.5 medium | 1.0.0 | 6.29 s | 10.43 s | 2/2 | 0/2 |
| Sonnet 5.5 medium | 1.1.0 | 4.19 s | 8.25 s | 2/2 | 0/2 |
| Sol 6.2 low | 1.1.0 | 10.80 s | 18.57 s | 2/2 | 0/2 |
| Sol 6.2 low, Fast | 1.1.0 | 9.25 s | 14.77 s | 2/2 | 0/2 |

The revised prompt asks for a small worked example and a plain-language reason each step works. On both problems Sonnet finished sooner with it. Codex advertised Fast for Sol and both Fast requests carried the service tier. Provider scheduling was not independently observable. With two cases these results warrant no change to defaults.

Sol reviewed Sonnet and Sonnet reviewed Sol. Each judge saw both settings for one problem in compact and expanded Reader views. The Water explanations skipped why a running maximum is safe. The Oranges examples needed to show how multiple sources spread simultaneously. Compact layouts clipped key takeaways. Try a rendered cross-section or minute-by-minute grid next, with the key rule above it.

## Repeat with a prepared study

Use the [study runbook](command.md) to prepare the identical inputs. The teaching phase has a separate cap of 12 calls in the same ledger. Planning and results use no inference.

```sh
wf rca experiment teach "$study" plan
wf rca experiment teach "$study" run
wf rca experiment results "$study"
# Replay each new receipt with answer.lua in an isolated Reader home.
# Save answer.png and review-answer-fullscreen.png under "$frames/<receipt>/".
wf rca experiment teach "$study" judge "$frames"
wf rca experiment results "$study"
```

The eight answers and four paired reviews used 370,726 reported tokens. To include a review and replay, inspect the recording, trim pairing and setup, and put the approved MP4 in the private catalog under `clips/<receipt>.mp4` before rebuilding the dashboard. Keep raw requests on loopback.
