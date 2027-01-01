# Share observability contracts across languages and keep evaluation separate

The Reader knows when a code section is complete, while every model caller needs to report timing, usage and outcomes consistently. We will consolidate logs, metrics and tracing in an independently versioned, modular observability family under `libraries/`. A separate evaluation family will use the same identifiers to connect those observations to prompt revisions, datasets, experiments and scores.

## Consequences

- Define names, types, units, required fields, privacy classifications and OpenTelemetry mappings in JSON Schema. Generate language bindings, documentation and validation tests. Run shared conformance cases in each language. Start with RCA and its evaluation tools, then migrate other consumers and enforce conformance in CI.
- Consumers pin semantic contract versions independently of application releases. CI requires a major version bump for incompatible changes. Preserve the contract version associated with each historical result.
- Keep the prompt registry in Git. Each entry identifies a revision, template, input schema and expected output schema. An experiment records the exact revisions it used so a later edit cannot silently change what a historical result describes.
- Keep Reader interpretation with the Reader. Shared instrumentation follows OpenTelemetry and OpenInference conventions. Storage, visualization and experiment services are replaceable so a vendor account is optional.
- Each experiment pins a model and effort for each stage under test. Check that the subscription can run the requested configuration. A failure stays attributed to that choice. Substituting another model would invalidate the comparison.
- Evaluate input interpretation, context selection, routing, solution and explanation generation, validation and correction separately and end to end. Automated decisions follow explicit usage and promotion policies. Reaching a limit stops new work without prompting for an override.
- The [Reader experiment policy](../plans/rca-reader/experiments.md) permits automatic promotion only on demonstrated improvement with passing correctness and regression checks. Keep the previous configuration available for rollback and retain the current one on inconclusive evidence.
