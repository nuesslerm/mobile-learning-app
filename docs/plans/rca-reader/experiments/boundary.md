# A1 · Following one Reader invocation

[Terminal capture](A1.cast) · run `run-031230fb93f54551` · tested application `ae6553b59`. This is a readback of private local evidence from [the capture study](../captures/journeys/replay/README.md). It used zero new calls.

## Who owns what

| Owner | Today | Migration |
| --- | --- | --- |
| `libraries/logging` | `SPEC.md`, `cases.json`, `callsite.json` and `spans.json` describe the shared behavior. Rust `telemetry` provides the redactor, service subscriber, one-shot OTLP sinks, span context, `Reading` and `MetricsSink`. TypeScript logging and tracing and Python's CLI tracing have their own consumers. | Add versioned JSON Schema and shared cases under `contracts/`. Generate Rust bindings and a reference. Use the existing subscriber, redactor and metrics sink. Pin the schema independently of the crate. Keep current APIs, filters and sinks. |
| RCA execution adapters | `cli-driver` translates Claude and Codex process events. The OpenCode generation adapter in `service-core` observes deltas. | Emit the same invocation ID, provider, requested and effective settings, queue and provider timings, first text, completion, outcome and observed usage. Preserve missing data, including calls with no text. Exclude bodies and credentials. |
| Reader | `service-core/src/application/ports/generation/measurement.rs` currently mixes invocation timing and usage with `Answer`, generation, level, role, repair and section boundaries. | Keep these Reader fields, acceptance, revision lineage and section parsing in RCA. Leave usable code and actual display observations to their respective parser and client. Keep the existing event and timing origins readable during adoption. |
| Private replay | `service/src/infrastructure/exec_opencode.rs` stores a debug request locally. `service-log` supports local log lookup. The study exporter joins the attempt event into a model row. `clis/pipeline/src/infrastructure/reader_replay.rs` writes replay metadata. `data/rca/replay.mts` resolves a request only for a local viewer. | Resolve opaque IDs independently of telemetry. Missing payloads must leave the timeline usable. Public bundles exclude private bodies. |
| `libraries/evaluation` and the Reader experiment command | Existing capture cases, deterministic checks and historical replay are inputs. | Store experiment, candidate, case, variant, repetition, step, stage, prompt and evaluator revisions alongside the observation version and trace identity. Evaluation owns scoring, budgets and comparisons. |

## Readback procedure

1. In the private OTLP trace export, follow `llm.chat` span `32d26f2a64826971` to its parent by span ID. Confirm `reader.generate` and the matching trace ID on both spans and the `reader.model_attempt` log.
2. Check the same answer and request identifiers on log and span. Resolve the matching model row in the run's `replay.json` by `requestId`. Verify the local request has model and parts. Never print them.
3. For this routing call the row occupies **902–2908 ms** of the recording. The log's first text minus attempt start equals **1822 ms**, relative to the call. The row width matches the log duration within 1 ms. Neither observation establishes when a learner saw code.
4. Verify `report.html` exists and decode the entire recording with `ffmpeg -v error -xerror -i run.mp4 -f null -`.

The historical export predates the new schema. Leave it unversioned and retain its original timing convention. Read new results by their pinned version. The Rust package can ship first because consumers pin their own registry versions and the viewer already tolerates missing request IDs. Keep credential-like field names out of new numeric usage mappings because the existing redactor masks keys containing “token”.
