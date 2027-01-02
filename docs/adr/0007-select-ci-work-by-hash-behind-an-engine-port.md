# Select CI work by hash, behind an engine port

CI selected whole packages by what changed since a base commit, sorted their **targets** into lanes, then asked the cache for each result after the jobs had started. A one-package edit started 50 jobs. CI now hashes every **target** before it starts any job and runs only those with no earlier pass. Lanes are gone: targets share a job unless they wait for a different build or need the machine to themselves.

`wf run` is the only entry point. It reaches Nx through a port with three operations: list targets and what they read, say which have already passed, and run them. The owner may move to Bazel, so nothing outside the adapter names Nx. The same holds for every build, test and CI tool: callers name its role, and the vendor's name stays in its adapter and the place that chooses it.

## Considered options

- Affected since the last green commit. It selects a target again after an unrelated change, and a warm repeat still starts every job.
- Lanes, which we had and dropped. They repeated what the target graph already says and kept targets with nearly the same setup in separate jobs.
- Separate graph, cache and test commands. Nx and Bazel each do all three together, so this would mean rebuilding parts of both.
- Using Nx directly. It is less code, but ties every workflow, hook and report to it.

## Consequences

- An undeclared input makes CI skip a target it should run. Complete declarations are a static rule, and the owner decided against a periodic uncached run as a second check.
- When the cache store is unreachable, planning fails instead of running everything.
- A move to Bazel would still need new target definitions. The port protects the callers, not the files in `tooling/build-engine`.
