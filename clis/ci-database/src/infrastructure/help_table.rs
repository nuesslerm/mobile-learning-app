//! The help text of `wf bucket state`, hand-maintained under `help/`; `clis/wf/tests/flow/surface.rs` checks it against the binary.
//! `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("bucket state", true, include_str!("help/wf__bucket__state.txt")),
    ("bucket state read", false, include_str!("help/wf__bucket__state__read.txt")),
    ("bucket state write", false, include_str!("help/wf__bucket__state__write.txt")),
];
