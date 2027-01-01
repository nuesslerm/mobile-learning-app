# Inspecting one call privately

For a controlled Unix debug build, set `RCA_PRIVATE_REPLAY_DIR` to an absolute, owner-only directory outside every report and upload root. The Reader adapter writes one mode-0600 JSON file there at termination, keyed by invocation UUID. A test host can opt into the same sink with `RecordingLinker` for the native adapters. Normal links have no sink. The service file writer is absent in release builds. Never publish this directory or a recording of its viewer.

Open the local replay on loopback with `?trace=1`. Expand the model row. Its request ID resolves under the local viewer's sibling `requests/` directory. Inspect request settings, text and attachments. New records include the received response, tool exchanges where emitted, outcome and the native turn message where applicable. A missing file leaves the timeline available. Old captures contain only the fields originally saved.

RCA can observe its own prompt, supplied history or session reference, attachment bytes or references, and the events returned by each CLI. It cannot reconstruct internal system prompts, the full contents of a resumed CLI session, hidden reasoning, unreported retries, or the provider's final transformed request. Redaction covers credential fields, known secret values and common inline credentials. Treat all private text, tool content and images as sensitive even after redaction.

[Redacted verification](B2.cast) covers three scripted native adapters, a historical hybrid browser replay and a separate public Reader bundle. The local browser recording stays alongside its private harness report.
