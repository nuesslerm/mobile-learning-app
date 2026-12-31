//! The help text of `wf cache` and `wf bucket serve`, hand-maintained under `help/`; `clis/wf/tests/flow/surface.rs` checks it against the binary.
//! `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("cache", true, include_str!("help/wf__cache.txt")),
    ("cache compiler", false, include_str!("help/wf__cache__compiler.txt")),
    ("cache status", false, include_str!("help/wf__cache__status.txt")),
    ("cache gc", false, include_str!("help/wf__cache__gc.txt")),
    ("cache purge", false, include_str!("help/wf__cache__purge.txt")),
    ("cache event", false, include_str!("help/wf__cache__event.txt")),
    ("bucket", true, include_str!("help/wf__bucket.txt")),
    ("bucket serve", false, include_str!("help/wf__bucket__serve.txt")),
];
