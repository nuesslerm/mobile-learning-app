//! `wf ci run-targets --stage <stage> --target <target> --projects <a,b> [--parallel <n>]`: one Nx target over the named projects through the
//! build cache, as `wf test run --stage` runs a stage's tasks. A generated job runs its targets with this instead of a bare `nx run-many`, so a task whose
//! inputs hash the same as an earlier pass replays from the Nx cache, Rust compiles go through sccache, and the run lands in the CI ledger and the unit costs.
use serde_json::json;
use wf_kit::args::{parse_spec, Positional, Spec};

const SPEC: Spec = Spec { values: &["stage", "lane", "target", "projects", "parallel"], positional: Positional::None, ..Spec::NONE };
/// Two cores on a hosted runner, the same as the hand-written stages.
const DEFAULT_PARALLEL: usize = 2;

pub fn run(rest: &[String]) -> Option<i32> {
    let args = parse_spec(rest, &SPEC)?;
    let (Some(stage), Some(target), Some(projects)) = (args.val("lane").or_else(|| args.val("stage")), args.val("target"), args.val("projects")) else {
        println!("{}", json!({ "ok": false, "error": "wf ci run-targets wants --lane (or --stage), --target and --projects", "next": "wf ci run-targets --lane rust-checks --target cargo-unit --projects crate-a,crate-b" }));
        return Some(2);
    };
    let projects: Vec<String> = projects.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
    if projects.is_empty() {
        println!("{}", json!({ "ok": true, "stage": stage, "target": target, "projects": [], "note": "no projects to run" }));
        return Some(0);
    }
    let parallel = args.val("parallel").and_then(|p| p.parse::<usize>().ok()).filter(|p| *p >= 1).unwrap_or(DEFAULT_PARALLEL);
    let root = crate::infrastructure::e2e_tests::repo();
    let nx = match crate::infrastructure::nx::bin(&root) {
        Ok(nx) => nx,
        Err(error) => {
            println!("{}", json!({ "ok": false, "stage": stage, "error": error, "next": "pnpm install --frozen-lockfile" }));
            return Some(1);
        }
    };
    let shim = match wf_bucket::cache::Shim::start(&root, crate::infrastructure::test_plan::stage_scope()) {
        Ok(shim) => shim,
        Err(error) => { println!("{}", json!({ "ok": false, "stage": stage, "error": error })); return Some(1); }
    };
    let env = wf_bucket::cache::env_of(&shim);
    let passed = crate::infrastructure::nx::run_many(&nx, &root, super::ci_units::RunScope::stage(stage), target, &projects, parallel, &env);
    let code = wf_bucket::cache::finish(shim, i32::from(!passed));
    let passed = code == 0;
    println!("{}", json!({ "ok": passed, "stage": stage, "target": target, "projects": projects, "verdict": if passed { "pass" } else { "fail" } }));
    Some(code)
}
