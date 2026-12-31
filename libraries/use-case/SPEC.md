# use-case: a use case and the one way to run it

An `application` layer exports use cases, their messages and answers, and ports ([`clean-architecture.md`](../../docs/solutions/architecture/clean-architecture.md), section 4). This library holds the types of the first two and runs a use case so that it is traced. Issue 121, section 5, has the decision.

| language | where | how a consumer takes it |
| --- | --- | --- |
| Rust | `rust/` (crate `use-case`) | the `mla` registry, `use-case = { version = "0.1", registry = "mla" }` |

TypeScript gets its implementation with the first feature that is converted.

## What it does

- **message**: a request to one use case. It names its answer and its error, and its type name is the use case's name.
- **handler**: the use case of one message. It takes its ports when it is built and does not trace anything itself.
- **bind**: the composition root turns a handler into a `UseCase` of its message. A route, a verb or a scheduler holds the `UseCase` and never sees the handler.
- **run**: opens the span `app.<Message>` of [`spans.json`](../logging/spans.json) with `app.use_case` and `app.outcome`, and hands the answer back unchanged. The outcome is `ok`, `error` (the span's status is an error too) or `cancelled` when the caller went away first. What the handler reads and writes is below that span, so one trace shows how many kinds of I/O the use case does.

A synchronous program (most of `clis/`) takes the same three from `use_case::blocking`: there a handler may borrow its ports and change them, and a message may borrow what it asks about. The span is the same.

## What enforces it

A crate opts in with `useCases = true` in its `[package.metadata.arch]` table on the day it is converted. From then on `application-exports-only-use-cases` refuses a public function in its `application` layer other than a handler's constructor, and `use-case-runs-through-its-binding` refuses a call of `handle`.

A converted package has a flow test in a binary of its own that drives each use case once and reads their names back with `testing::Traced` (feature `testing`).
