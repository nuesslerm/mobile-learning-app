//! The built `electron-run` binary, driven through its arguments: the verbs, the dry-run plans and the refusals.

use std::process::{Command, Output};

fn run(args: &[&str], envs: &[(&str, &str)], removed: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_electron-run"));
    command.args(args);
    for key in removed {
        command.env_remove(key);
    }
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("electron-run runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn given_no_verb_when_run_then_it_prints_the_usage_and_exits_2() {
    let out = run(&[], &[], &[]);

    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("usage: electron-run <setup|teardown|status> [--dry-run]"));
}

#[test]
fn given_an_unknown_verb_when_run_then_it_prints_the_usage_and_exits_2() {
    let out = run(&["explode"], &[], &[]);

    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("usage:"));
}

#[test]
fn given_setup_with_dry_run_when_run_then_the_plan_lists_each_pool_users_rule_and_launchd_files_and_nothing_is_changed() {
    let out = run(&["setup", "--dry-run"], &[("USER", "alice")], &["SUDO_USER"]);
    let plan = text(&out.stdout);

    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(plan.contains("write /var/db/mimic-run/1.rules (644)"));
    assert!(plan.contains("write /var/db/mimic-run/1.plist (644)"));
}

#[test]
fn given_setup_with_dry_run_and_no_user_to_name_when_run_then_it_fails_saying_so() {
    let out = run(&["setup", "--dry-run"], &[], &["SUDO_USER", "USER"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("no SUDO_USER or USER"));
}

#[test]
fn given_teardown_with_dry_run_when_run_then_the_plan_removes_each_pool_user() {
    let out = run(&["teardown", "--dry-run"], &[], &[]);
    let plan = text(&out.stdout);

    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(plan.contains("dscl . -delete /Users/mimic-run-1"));
}

#[test]
fn given_status_when_run_then_it_prints_the_pool_as_one_json_document() {
    let out = run(&["status"], &[], &[]);
    let json: serde_json::Value = serde_json::from_str(text(&out.stdout).trim()).expect("status is JSON");

    assert!(out.status.success());
    assert!(json["pool"].is_array());
    assert!(json["sudoers"].is_boolean());
}
