# Model invocation 1.1.0

Generated from the schema. Times are relative to dispatch. Queue time precedes dispatch. Omit unobserved values. Trace and span IDs come from the active context.

| Field | Type | Required | Unit | Privacy | OTLP key |
| --- | --- | --- | --- | --- | --- |
| `candidate` | string | false | 1 | metadata | `app.candidate` |
| `case` | string | false | 1 | metadata | `app.case` |
| `cli` | string | false | 1 | metadata | `app.cli.version` |
| `contract` | string | true | 1 | metadata | `app.contract` |
| `duration_ms` | integer | true | ms | metadata | `app.model.duration_ms` |
| `effort` | string | false | 1 | metadata | `app.reasoning.effort` |
| `experiment` | string | false | 1 | metadata | `app.experiment` |
| `first_activity_ms` | integer | false | ms | metadata | `app.model.first_activity_ms` |
| `first_text_ms` | integer | false | ms | metadata | `app.model.first_text_ms` |
| `input` | integer | false | {token} | metadata | `app.usage.input` |
| `input_hash` | string | false | 1 | metadata | `app.input_hash` |
| `invocation` | string | true | 1 | metadata | `app.invocation.id` |
| `method` | string | true | 1 | metadata | `app.observation.method` |
| `model` | string | false | 1 | metadata | `llm.model_name` |
| `outcome` | string | true | 1 | metadata | `app.outcome` |
| `output` | integer | false | {token} | metadata | `app.usage.output` |
| `prompt_revision` | string | false | 1 | metadata | `app.prompt_revision` |
| `provider` | string | true | 1 | metadata | `gen_ai.provider.name` |
| `queue_ms` | integer | false | ms | metadata | `app.model.queue_ms` |
| `repetition` | integer | false | 1 | metadata | `app.repetition` |
| `reported_cost` | number | false | USD | metadata | `app.reported_cost` |
| `requested_model` | string | true | 1 | metadata | `gen_ai.request.model` |
| `revision` | string | false | 1 | metadata | `app.revision` |
| `stage` | string | false | 1 | metadata | `app.stage` |
| `step` | string | false | 1 | metadata | `app.step` |
| `variant` | string | false | 1 | metadata | `app.variant` |
