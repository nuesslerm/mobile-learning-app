//! The help text of `wf ship` and of `wf vm logs` and `wf vm net` (`net resolve` is in `clis/wf-vmops`), hand-maintained under `help/`; `clis/wf/tests/flow/surface.rs` checks it against the binary.
//! `(command path, bare invocation prints the help to stderr and exits 1, help text)`.
pub const HELP: &[(&str, bool, &str)] = &[
    ("ship", false, include_str!("help/wf__ship.txt")),
    ("ship eas", false, include_str!("help/wf__ship__eas.txt")),
    ("ship build", false, include_str!("help/wf__ship__build.txt")),
    ("ship promote", false, include_str!("help/wf__ship__promote.txt")),
    ("ship retire", false, include_str!("help/wf__ship__retire.txt")),
    ("vm", true, include_str!("help/wf__vm.txt")),
    ("vm logs", false, include_str!("help/wf__vm__logs.txt")),
    ("vm net", true, include_str!("help/wf__vm__net.txt")),
    ("vm net auth-key", false, include_str!("help/wf__vm__net__auth-key.txt")),
    ("vm net auth-key status", false, include_str!("help/wf__vm__net__auth-key__status.txt")),
    ("vm net device", true, include_str!("help/wf__vm__net__device.txt")),
    ("vm net device list", false, include_str!("help/wf__vm__net__device__list.txt")),
    ("vm net device retire", false, include_str!("help/wf__vm__net__device__retire.txt")),
    ("vm net up", false, include_str!("help/wf__vm__net__up.txt")),
];
