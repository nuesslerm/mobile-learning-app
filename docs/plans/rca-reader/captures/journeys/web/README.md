# Web Reader journeys

[Receipts, recordings and answers](results.json) · [Simulator comparison](../simulator/README.md) · [Reader driver](../reader.lua) · [Window acquisition](../../comparison/acquisition.json)

## Python

All five pairs reached the web Reader. All five reopened with the same final answer in chat, including the 4,092-character screenshot revision. Each pair used the same mode, input bytes and source order as its iPhone counterpart. A new press ID and a new conversation for each pair kept histories separate. The four AX and hybrid follow-ups reused the first answer. The screenshot follow-up added the new image and generated a replacement, preserving both sources. These decisions matched the simulator.

| Browser and case | Mode | Source | Reader and chat | Step 1 / 2 | Saved characters | Report |
| --- | --- | --- | --- | --- | ---: | --- |
| Chrome oranges · python | ax | [Manifest](../../comparison/acquisition.json) | [Recording](py-chrome-oranges.mp4) | complete / repeat | 4,717 | `run-b05cbc7217f51a95` |
| Chrome flight · python | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](py-chrome-flight.mp4) | complete / repeat | 4,306 | `run-f48200c12663543c` |
| Firefox oranges · python | hybrid | [Manifest](../../comparison/acquisition.json) | [Recording](py-firefox-oranges.mp4) | complete / repeat | 4,124 | `run-21662e405c37a8d2` |
| Firefox flight · python | ax | [Manifest](../../comparison/acquisition.json) | [Recording](py-firefox-flight.mp4) | complete / repeat | 3,499 | `run-06a4deebdb4d5b9f` |
| Chrome flight · fold | screenshot | [Manifest](../../comparison/acquisition.json) | [Recording](check-chrome-flight.mp4) | complete / revised | 4,092 | `run-c094c91eaa3034cd` |

The five pairs passed 44/44 vector checks, counting each press. Four pairs ran unchanged programs twice. On iPhone the corresponding count was 40/44. The earlier Firefox hybrid solution lost a BFS minute. This web run produced a different program and counted that minute. The devices received separate inferences on different revisions, so this comparison cannot attribute the improvement to the web client. The [same-answer check](../cues/README.md) isolates presentation.

The first checker passed a city count and edge list to a Flight Discount function expecting the entire input string. That produced a TypeError on four vectors twice. The original 36/44 result remains in originalChecks. Passing the same four inputs as multiline strings to the unchanged function gave the expected integer prices. Both sets of program digests match. The checks exercise function behavior. They do not prove the program can be submitted unmodified as a command-line solution or meets every time limit.

## Reproduce

Follow the [simulator steps](../simulator/README.md#reproduce) with a local export built by `wf test prepare --web`, paired to the hosted service and chat. Use an isolated landscape iPhone 15 Pro browser profile and the same [debug sender](../trigger/README.md). With the paired profile open, run the following in the journeys directory.

```sh
wf browser test reader.lua --device "$DEVICE" --reuse-device \
  --env APP_URL="$LINK" --env out="$OUT" --env entry=return \
  --test-output-dir "$OUT/harness"
```

Record both submissions. Read every page of thread.history using the last event sequence until more is false. Compare the selected answer to the last saved turn and the bounded desktop chat projection. Check the visible reply independently. All five harness reports reached the metrics service. Public excerpts omit source inspection and cover third-party statements. Use the private uncut bundle for timing. The recorded screen is 2628 × 1374 pixels. Each web observation is an upper bound measured after settlement.
