//! The scripted CLI as a program of its own, for a runner that copies it under the names `claude`, `codex` and `opencode` (the mimic
//! provisioning, a chain's `--scripted-cli`). Tests do not build it: their own binary hosts the fake (`exec_testkit::fakes`).
fn main() {
    exec_testkit::fakes::scripted_cli_main()
}
