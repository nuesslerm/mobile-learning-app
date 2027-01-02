# use-case: a use case and the one way to run it

An `application` layer exports use cases, their messages and answers, and ports ([`clean-architecture.md`](../../docs/solutions/architecture/clean-architecture.md), section 4). This library holds the types of the first two and runs a use case so that it is traced. Issue 121, section 5, has the decision.

| language | where | how a consumer takes it |
| --- | --- | --- |
| Rust | `rust/` (crate `use-case`) | the `mla` registry, `use-case = { version = "0.2", registry = "mla" }` |
| TypeScript | `ts/` (package `@lib/use-case`) | `workspace:*` |

## What it does

- **message**: a request to one use case. It names its answer and its error, and its type name is the use case's name.
- **handler**: the use case of one message. It takes its ports when it is built and does not trace anything itself.
- **bind**: the composition root turns a handler into a `UseCase` of its message. A route, a verb or a scheduler holds the `UseCase` and never sees the handler.
- **run**: opens the span `app.<Message>` of [`spans.json`](../logging/spans.json) with `app.use_case` and `app.outcome`, and hands the answer back unchanged. The outcome is `ok`, `error` (the span's status is an error too) or `cancelled` when the caller went away first. What the handler reads and writes is below that span, so one trace shows how many kinds of I/O the use case does.

A synchronous program (most of `clis/`) takes the same three from `use_case::blocking`: there a handler may borrow its ports and change them, and a message may borrow what it asks about. The span is the same.

In TypeScript a handler is a function of its message and its ports, and `bindUseCases(handlers, ports)` returns the one function that runs them: `run({ kind: 'LendBook', id })`. A message says its name itself (`kind`), because a release build shortens the names of classes and functions. Three more differences:

- **The span travels with the ports.** JavaScript on a phone does not know which span is active after an `await`. The binding hands the handler its ports with the span attached, so a second call is below the use case like the first. A handler that takes something from outside in another way, such as an import, loses that.
- **An answer may come at once.** A message whose answer is a promise is awaited; one whose answer is not returns it directly, which a React render needs.
- **An abort is `cancelled`.** An error named `AbortError` is not a failure.

## What enforces it

A crate opts in with `useCases = true` in its `[package.metadata.arch]` table on the day it is converted. From then on `application-exports-only-use-cases` refuses a public function in its `application` layer other than a handler's constructor, and `use-case-runs-through-its-binding` refuses a call of `handle`.

The app's features have the same two rules as lint rules in `@lib/lint-rules`, switched on per feature in `frontend/.oxlintrc.json`. A feature's `state/` exports handlers, hooks, providers and types; a hook that hands out ports is refused, because what a hook asks of a port has no use case.

A converted package has a flow test in a binary of its own that drives each use case once and reads their names back with `testing::Traced` (feature `testing`), or `traceUseCases()` from `@lib/use-case/testing`.
