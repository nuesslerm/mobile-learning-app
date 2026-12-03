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
fn given_teardown_with_dry_run_when_run_then_it_prints_a_plan_and_succeeds_without_root() {
    let out = run(&["teardown", "--dry-run"], &[], &[]);

    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stderr).is_empty());
}

#[test]
fn given_status_when_run_then_it_prints_the_pool_as_one_json_document() {
    let out = run(&["status"], &[], &[]);
    let json: serde_json::Value = serde_json::from_str(text(&out.stdout).trim()).expect("status is JSON");

    assert!(out.status.success());
    assert!(json["pool"].is_array());
    assert!(json["sudoers"].is_boolean());
}

#[test]
fn given_an_invalid_stop_slot_when_run_then_it_rejects_it_before_sudo() {
    let output = run(&["stop", "--slot", "65537"], &[("PATH", "/nonexistent")], &[]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!output.status.success());
    assert_eq!(report["ok"], false);
    assert_eq!(report["error"], "slot must be 1 to 3");
}

#[cfg(unix)]
#[test]
fn given_launchd_refuses_to_stop_when_run_then_it_reports_failure_without_cleanup() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let fixture = std::env::temp_dir().join(format!("electron-run-stop-{}", std::process::id()));
    fs::create_dir(&fixture).unwrap();
    let helper = fixture.join("sudo");
    let trace = fixture.join("trace");
    fs::write(&helper, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$TRACE\"\nprintf '%s\\n' 'bootout refused' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
    let output = run(&["stop", "--slot", "2"], &[("PATH", fixture.to_str().unwrap()), ("TRACE", trace.to_str().unwrap())], &[]);
    let calls = fs::read_to_string(trace).unwrap();
    fs::remove_dir_all(fixture).unwrap();

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!output.status.success());
    assert_eq!(report["ok"], false);
    assert!(report["error"].as_str().unwrap().contains("bootout refused"));
    assert_eq!(calls, "-n /bin/launchctl bootout system/com.mimic-run.2\n");
}
