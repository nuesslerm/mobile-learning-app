use serde_json::json;
use std::process::Command;
use wf_kit::args::{parse_spec, Positional, Spec};

const RENDER_PACKAGES: &[&str] = &["mla-tamagui", "@feature/coding-agent", "@feature/settings"];
const RENDER_OPTIONS: Spec = Spec {
    values: &["skin"],
    positional: Positional::None,
    ..Spec::NONE
};

pub fn run(args: &[String]) -> Option<i32> {
    let (verb, options) = args.split_first()?;
    match verb.as_str() {
        "frames" => wf_kit::json_mode::run(options, wf_bench::run_perf_frames),
        "renders" => wf_kit::json_mode::run(options, renders),
        _ => None,
    }
}

fn renders(args: &[String]) -> Option<i32> {
    let parsed = parse_spec(args, &RENDER_OPTIONS)?;
    let skin = parsed.val("skin").unwrap_or("tamagui");
    if !["tamagui", "orca"].contains(&skin) {
        eprintln!("--skin must be tamagui or orca");
        return Some(2);
    }
    let root = wf_kit::root::repo_root();
    let mut failed = Vec::new();
    for package in RENDER_PACKAGES {
        let status = Command::new("pnpm")
            .current_dir(&root)
            .args([
                "--filter",
                package,
                "--fail-if-no-match",
                "exec",
                "vitest",
                "run",
            ])
            .args([
                "--config",
                "vitest.flow.config.ts",
                "--configLoader",
                "runner",
                "renderBudgets.flow.test.tsx",
            ])
            .env("FLOW_SKIN", skin)
            .status();
        match status {
            Ok(status) if status.success() => {}
            Ok(_) => failed.push(*package),
            Err(error) => {
                eprintln!("cannot run pnpm: {error}");
                return Some(1);
            }
        }
    }
    if !failed.is_empty() {
        eprintln!("render budgets failed in {}", failed.join(", "));
        return Some(1);
    }
    wf_kit::json_mode::set_result(json!({ "skin": skin, "packages": RENDER_PACKAGES }));
    Some(0)
}
