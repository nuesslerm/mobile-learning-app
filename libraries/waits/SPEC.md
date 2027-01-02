# waits: waiting for an event, never for a guessed duration

One contract, one implementation per language, one conformance suite (`cases.json`) that every implementation runs.
Issue 128 has the history; `docs/solutions/architecture/spec-plus-one-implementation-per-language.md` has the pattern.

| language | where | how a consumer takes it |
| --- | --- | --- |
| Rust | `rust/` (crate `waits`) | the `mla` registry, `waits = { version = "0.3", registry = "mla" }` |
| TypeScript | `ts/` (`@lib/waits`) | `"@lib/waits": "workspace:*"` |
| shell | `sh/wait.sh` | `source libraries/waits/sh/wait.sh` |

## The operations

- **until** (`wait_until`, `waitUntil`, `waits_until`): run a probe until it reports the event, or miss at the deadline. The probe runs once before any deadline is checked, so a zero deadline still probes. A miss says `<what> did not happen within <deadline in ms> ms`.
- **retry** (`retry`, `retry`, `waits_retry`): run an operation until it succeeds, at most `attempts` times (at least one), pausing `first`, doubling up to `longest`. When the attempts are spent the failure says `<what> failed <n> times, last: <last>` and keeps the last failure (the shell returns the last exit code).
- **output** (`output`, `output`, `waits_output`): run a child program to completion with its stdin closed (or, when the caller gives an `input`, fed that input and then closed) and hand back its exit code with what it wrote to stdout and stderr (the shell leaves stdin and both streams to the caller: `< /dev/null` closes stdin, a pipe feeds it, `$(...)` captures the streams). Both streams are read while the child runs, so a large output never stalls it. At the deadline the child is killed and the miss says `<what> did not happen within <deadline in ms> ms`; callers name the wait `the child to exit`.
- **status** (`status`, `status`, `waits_status`): the same for a child that keeps the caller's stdin, stdout and stderr; it hands back the exit code, and a miss kills the child and reads the same.
- **spawn** (Rust `spawn`): start a child the caller follows and ends itself, such as a server.
- **for a tokio child** (Rust, feature `tokio-process`): `spawn_async` and `output_async` do the same without blocking a thread; `run_async` starts a child and leaves reading and ending it to the caller, for limits `output` does not have.
- **connect** (Rust `connect`): open a TCP connection to the first address that answers, with one deadline for all of them.
- **ample deadlines** (Rust `TOOL_DEADLINE`, 600 s, and `CONNECT_DEADLINE`, 30 s): for a program or service that normally answers at once, where only a hang reaches the deadline.
- **pace** (`pace`, `pace`): let a duration pass because the duration is the behaviour itself (input timing, a frame rate, a simulated latency). Never a stand-in for an event. Rust and TypeScript only; shell has no use for it.
- **within a deadline** (TypeScript `withinDeadline`, Rust `tokio::time::timeout`, shell `timeout`): race a promise against a named deadline; a miss is `Missed`, and the timer never outlives the promise. A language idiom, not a conformance case.

- **duration** (`parse_duration`, `parseDuration`, `waits_ms`): the text `500ms`, `30s`, `2m`, `1h` or a bare number of seconds, as milliseconds; anything else (empty, a negative or fractional number, an unknown unit) is refused. Every tool that takes a duration on its command line uses it, so no tool carries its own parser.

Polling is the library's business: Rust and TypeScript poll from 1 ms up to 50 ms; the shell runs its probe, a process, at most once per `--every` (default 1 s).
In Rust, every child process and connection is a `tracing` span: `process.run.<program>`, `process.start.<program>` and `socket.connect`, with the caller and whether it worked. A span names the program, never its arguments.
Every wait names what it waits for. These libraries hold the only timers `wf check --waits` lets stand in for an event.

## Conformance

`cases.json` is a list of cases `{ name, op, what, ..., script, expect }`. `script` is what each call does in order, the last entry repeating: an exit code, 0 meaning the event happened (or the attempt succeeded). `expect` has `ok`, optionally `calls` (how many times the probe or operation ran), `last` and the exact `message`.
Each language's test builds a scripted probe from `script` and asserts `expect`. A new case goes in the file, never in one language's test.
