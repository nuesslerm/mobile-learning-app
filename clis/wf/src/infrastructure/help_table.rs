//! The help text of every command `wf` serves itself, hand-maintained under `help/` (the crates that serve a command own its text: `wf rca ask`,
//! `wf rca plan` and `wf rca ladder` are in `clis/rca`, `wf android` and `wf browser` in `clis/wf-harness`, `wf bench cli` in `clis/wf-bench`, `wf ci` is in `clis/pipeline`,
//! `wf cache` in `clis/build-cache`, `wf secret` in `clis/secrets` but `secret login`, which is in `clis/wf-login`, `ship` in `clis/deploy`, `vm` in `clis/deploy` but
//! `vm exec` and `vm net resolve`, which are in `clis/wf-tailnet`, `repo bundle` in `clis/pipeline`); `clis/wf/tests/flow/surface.rs` checks every
//! crate's table against the binary. `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("", true, include_str!("help/wf.txt")),
    ("test", false, include_str!("help/wf__test.txt")),
    ("fuzzer", true, include_str!("help/wf__fuzzer.txt")),
    ("content", true, include_str!("help/wf__content.txt")),
    ("check", false, include_str!("help/wf__check.txt")),
    ("perf", true, include_str!("help/wf__perf.txt")),
    ("perf renders", false, include_str!("help/wf__perf__renders.txt")),
    ("perf frames", false, include_str!("help/wf__perf__frames.txt")),
    ("perf history", false, include_str!("help/wf__perf__history.txt")),
    ("perf report", false, include_str!("help/wf__perf__report.txt")),
    ("perf seal", false, include_str!("help/wf__perf__seal.txt")),
    ("perf stream", false, include_str!("help/wf__perf__stream.txt")),
    ("buoy", true, include_str!("help/wf__buoy.txt")),
    ("buoy start", false, include_str!("help/wf__buoy__start.txt")),
    ("buoy tools", false, include_str!("help/wf__buoy__tools.txt")),
    ("buoy call", false, include_str!("help/wf__buoy__call.txt")),
    ("buoy devices", false, include_str!("help/wf__buoy__devices.txt")),
    ("buoy doctor", false, include_str!("help/wf__buoy__doctor.txt")),
    ("log", true, include_str!("help/wf__log.txt")),
    ("log emit", false, include_str!("help/wf__log__emit.txt")),
];
