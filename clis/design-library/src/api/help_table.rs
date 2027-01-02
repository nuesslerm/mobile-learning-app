//! The help text of `wf design`, hand-maintained under `help/`. `clis/wf/tests/flow/surface.rs` checks it against the binary.
//! `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("design", true, include_str!("help/wf__design.txt")),
    ("design app", false, include_str!("help/wf__design__app.txt")),
    ("design capture", false, include_str!("help/wf__design__capture.txt")),
    ("design coverage", false, include_str!("help/wf__design__coverage.txt")),
    ("design film", false, include_str!("help/wf__design__film.txt")),
    ("design fidelity", false, include_str!("help/wf__design__fidelity.txt")),
    ("design judge", false, include_str!("help/wf__design__judge.txt")),
    ("design layout", false, include_str!("help/wf__design__layout.txt")),
    ("design pack", false, include_str!("help/wf__design__pack.txt")),
    ("design publish", false, include_str!("help/wf__design__publish.txt")),
    ("design refresh", false, include_str!("help/wf__design__refresh.txt")),
    ("design screen", false, include_str!("help/wf__design__screen.txt")),
    ("design script", false, include_str!("help/wf__design__script.txt")),
    ("design sheet", false, include_str!("help/wf__design__sheet.txt")),
    ("design stale", false, include_str!("help/wf__design__stale.txt")),
    ("design structure", false, include_str!("help/wf__design__structure.txt")),
    ("design tokens", false, include_str!("help/wf__design__tokens.txt")),
    ("design twins", false, include_str!("help/wf__design__twins.txt")),
    ("design undeclared", false, include_str!("help/wf__design__undeclared.txt")),
    ("design unpublished", false, include_str!("help/wf__design__unpublished.txt")),
];
