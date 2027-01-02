//! The help text of `wf run`, hand-maintained under `help/`: `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("run", true, include_str!("help/wf__run.txt")),
];
