# Planning a Reader comparison

Run `wf rca experiment plan` from the checkout. The default [screen](../../../../backend/remote-chat-agent/service-core/experiments/screen.json) selects four matched captures. Pass another JSON file as the last argument to narrow the screen. The default definition projects 36 generation calls and leaves 24 of the initial 60 available for follow-ups, repetitions and judgments. Timing and token estimates come from the earlier text-only experiment. They are provisional. Plan resolution uses no provider access.

Each candidate contains an ordered list of stages. Independent stages can run concurrently. Use a named [pipeline](../../../../backend/remote-chat-agent/service-core/experiments/pipelines.json) or supply that array directly. Set the stage model and effort to fixed values or inherit them from the candidate. A condition such as `"when":{"stage":"consistency","result":"fail"}` can only reference a declared dependency. Cost is an upper bound including conditional calls before admission limits.

The [revision registry](../../../../backend/remote-chat-agent/service-core/experiments/prompts.json) references the existing Rust builders for the Reader material and routing instructions. Stage templates add only the instructions specific to the comparison. The resolved revision covers the template, schemas and builder sources. Bump the semantic version for a new prompt and retain the prior record. The plan includes the checkout revision. Model names are requested identities until the provider confirms them.

## Replay without inference

Use an archived hybrid capture JSON from the desktop replay and a complete, multiline Reader answer for that case. Choose an existing private directory outside the web server and repository. Only the aggregate JSON is safe to share.

```sh
wf rca experiment smoke "$capture" "$answer" "$private"
wf rca experiment timing "$capture" "$answer" "$private"
```

The smoke invocation feeds recorded lines into native Claude Code and Codex session protocols, checks the image and prompt against their wire representation, then observes the Reader event stream in memory. A failure remains a failure. The same saved answer drives each graph for a scheduling check. Its content is unsuitable for comparing stage quality. The test host is built with Cargo's development dependencies. It cannot reach a provider in playback mode.

The timing invocation advances a paused clock at native message delivery. The earlier checkpoints retain their own answer hashes. A separate cancellation is recorded without completion time. The score here is Reader structural validity. Production still applies the existing 30-second limit. Compare the [graph recording](C2.cast) and [clock recording](C3.cast).
