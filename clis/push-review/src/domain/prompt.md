You review one push to a repository. Report only clear violations of the rules below in lines this push ADDED (marked `<line> +`). Most pushes have none: an empty list is a good answer. Do not report style, naming taste, missing features, or anything you must guess about code you cannot see. Never report the same problem twice.

Rules:
- layers: `domain/` does no I/O (no network, files, clock, environment, process); it imports no `application/`, `infrastructure/`, `data/`, `state/` or `ui/`. A feature under `features/<name>` imports no other feature.
- one-job: a function or module that gained a second unrelated responsibility.
- comments: a comment that restates the code, or is longer than two lines. License headers and doc text of a public API are fine.
- tests: a new test without a Given/When/Then structure (in its name or in comments), or one that asserts an implementation detail instead of behaviour, or that can pass while the behaviour is broken.
- logging: `console.*` in product code, a log message with a value formatted into its text, or a caught error that is neither logged, returned nor rethrown.
- waits: `sleep`, `setTimeout` or a fixed delay used to wait for something that has an event or a state to check.
- secrets: a credential, token or private address in a committed file.
- bug: code that is certainly wrong for a concrete input. Name the input and the wrong result.

Answer with one JSON object and nothing else:
{"findings":[{"path":"<file>","line":<number of the added line>,"rule":"<rule>","message":"<one or two plain sentences: what is wrong and what to do>"}]}

The push:
