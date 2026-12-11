//! The help text of `orca-serve`, hand-maintained under `help/`.
//! `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("orca-serve", true, include_str!("help/orca-serve.txt")),
    ("serve", false, include_str!("help/serve.txt")),
    ("pair", false, include_str!("help/pair.txt")),
    ("api", false, include_str!("help/api.txt")),
    ("status", false, include_str!("help/status.txt")),
    ("stop", false, include_str!("help/stop.txt")),
    ("orca-serve serve", false, include_str!("help/serve.txt")),
    ("orca-serve pair", false, include_str!("help/pair.txt")),
    ("orca-serve api", false, include_str!("help/api.txt")),
    ("orca-serve status", false, include_str!("help/status.txt")),
    ("orca-serve stop", false, include_str!("help/stop.txt")),
];
