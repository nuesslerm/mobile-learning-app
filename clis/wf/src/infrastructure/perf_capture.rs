//! `wf test run --performance`: the performance suites of the hosts, recorded, and what earlier recordings say.
use wf_kit::performance::{run, runner};

/// Record the RCA integration suite or import a previously captured CI database.
pub fn integration(args: &[String]) -> Option<i32> {
    let opts = wf_kit::args::parse_none(args, &["db", "profile", "merge", "report", "keep-days", "keep-runs", "host", "port"], &["performance", "send", "catalog", "prune", "serve", "check-screens"])?;
    if [opts.flag("catalog"), opts.val("report").is_some(), opts.val("merge").is_some(), opts.flag("prune"), opts.flag("serve"), opts.flag("check-screens")].into_iter().filter(|active| *active).count() > 1 { return None; }
    let root = wf_kit::root::repo_root();
    let mut cmd = runner();
    for key in ["db", "profile"] {
        if let Some(value) = opts.val(key) { cmd.arg(format!("--{key}")).arg(value); }
    }
    if opts.flag("send") { cmd.arg("--send"); }
    if opts.flag("check-screens") {
        cmd.arg("--check-screens");
    } else if opts.flag("serve") {
        cmd.arg("--serve");
        for key in ["host", "port"] {
            if let Some(value) = opts.val(key) { cmd.arg(format!("--{key}")).arg(value); }
        }
    } else if opts.flag("prune") {
        cmd.arg("--prune");
        for key in ["keep-days", "keep-runs"] {
            if let Some(value) = opts.val(key) { cmd.arg(format!("--{key}")).arg(value); }
        }
    } else if let Some(path) = opts.val("report") {
        cmd.arg("--report").arg(path);
    } else if opts.val("merge").is_some() {
        cmd.arg("--merge").args(opts.values("merge"));
    } else {
        let filter = if opts.flag("catalog") {
            cmd.arg("--catalog");
            "catalog::"
        } else {
            cmd.arg("--budgets").arg(root.join("clis/app-bench/scenarios/rca-hosts-trace.json"));
            "performance::"
        };
        let tests = toolchain::compiler::test(&root.join("clis/Cargo.toml"));
        cmd.arg("--").arg(tests.get_program()).args(tests.get_args())
            .args(["-p", "orca-serve", "-p", "t3-serve", "--test", "integration", filter, "--", "--ignored", "--test-threads=1"]);
    }
    Some(run(&mut cmd))
}
