# Flow file

`{ "steps": [ … ] }`. The steps run in order and the first one that fails ends the test. A step is an object with one of these keys:

| step | does |
|---|---|
| `{ "tap": "<testID>" }` | taps the element; fails when it is not on the screen right now, or is disabled |
| `{ "type": "<text>", "into": "<testID>" }` | types into a field; fails when it is not on the screen right now |
| `{ "waitFor": "<testID>" }` | waits until the element is on the screen, 5 seconds at most |
| `{ "expect": "<testID>", "text": "<text>" }` | fails unless the element is on the screen right now with exactly this text |

There is no step that waits for a fixed time.
