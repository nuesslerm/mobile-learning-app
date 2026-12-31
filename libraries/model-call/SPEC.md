# model-call: one prompt to rca's ladder, one deadline, one error shape

A thin client of the rca service's `runs.ask` (agent API). It holds no fallback logic: which model answers is the ladder's business (`libraries/rca-core`), never the caller's. Issue 131 (D6) has the history; the owner chose a per-job rca service as the carrier of the model call (12 Dec).
Pattern: `docs/solutions/architecture/spec-plus-one-implementation-per-language.md`. One contract, one implementation per language, one conformance suite (`cases.json`).

| language | where | how a consumer takes it |
| --- | --- | --- |
| Rust | `rust/` (crate `model-call`) | the `mla` registry, `model-call = { version = "0.1", registry = "mla" }` |

Its readers are `rca-code ask` (the way for a shell script: `--json`, `--advisory`) and the CI review (`clis/push-review`). There is no TypeScript or shell implementation, since nothing would read it; one that is added runs `cases.json`.

## The operation

**ask** (`ask`): hand one prompt (with the optional `shape`, `models`, `cwd`, `caller`) to the service and return the run it reports. The answer is the run as JSON: `ok`, `output.text`, `reason`, `lastOutput.text`.

- **Deadline.** `deadline` bounds each attempt (opening the socket and the answer). A miss is the code `TIMEOUT`.
- **Retry.** At most `attempts` attempts (at least one), pausing `first`, doubling up to `longest`. Only `CONNECT` and `DISCONNECTED` retry: the socket was never opened or dropped. `TIMEOUT` never retries (the request may have started a model run that costs), nor does `UNAUTHORIZED`, `PROTOCOL` or an error the service answered with (`INVALID_PARAMS`, `LEDGER_UNAVAILABLE`, ...).
- **A run that did not pass is an answer, not an error.** `ok: false` comes back as the run; the caller reads `reason`. Nothing here picks another model.
- **Error shape.** A failure is `{ code, message }`, printed `<code>: <message>`. When transient failures spend every attempt the message is `runs.ask failed <n> times, last: <code>: <message>` and the code is the last one.

## Conformance

`cases.json` is a list of `{ name, params?, options, script, expect }`. `script` is what each attempt answers in order, the last entry repeating: `{ "run": {...} }` or `{ "error": { code, message } }`. `expect` has `ok`, `calls` (attempts made), and either `run` or `code` with the exact `message` (the failure's own, without the `<code>: ` that printing adds). A new case goes in the file, never in one language's test.
