use crate::proxy_support::Tool;
use crate::support::mimic;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const DEVICE: &str = "4A870D23-C9FC-471B-A279-F5BF2736C28B";
const SERVICE: &str = "Fixture Network";

const IOS: &str = r#"#!/usr/bin/env python3
import hashlib, json, os, pathlib, sys
_, platform, command, action, *args = sys.argv
assert platform == "ios"
path = pathlib.Path(os.environ["IOS_FIXTURE_STATE"])
state = json.loads(path.read_text())
def val(flag):
    return args[args.index(flag) + 1]
assert val("--device") == "4A870D23-C9FC-471B-A279-F5BF2736C28B"
result = None
if command == "proxy":
    assert val("--service") == os.environ["IOS_FIXTURE_SERVICE"]
    session = val("--managed-session")
    assert len(session) == 64 and "--allow-host-proxy" in args
    if action == "get":
        result = state["proxy"]
    elif action == "set":
        assert "protected" not in state
        state["protected"] = [session, state["proxy"]]
        state["proxy"] = {"address": val("--address")}
    else:
        point = state.pop("protected", None)
        if point:
            assert point[0] == session
            state["proxy"] = point[1]
        assert not sys.stdin.read()
        result = {"restored": point is not None, "proxy": state["proxy"]}
elif command == "trust":
    if action == "add":
        cert = sys.stdin.buffer.read()
        assert b"PRIVATE KEY" not in cert and cert[:1] == b"\x30"
        fp = "sha256:" + hashlib.sha256(cert).hexdigest()
        state["trusted"].append(fp)
    else:
        fp = val("--fingerprint")
        if action == "remove":
            state["trusted"] = [row for row in state["trusted"] if row != fp]
        result = {"trusted": fp in state["trusted"]}
else:
    raise RuntimeError("unknown command")
path.write_text(json.dumps(state))
print(json.dumps({"ok": True, "result": result}))
"#;

fn state(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

fn exercise(crash: bool) {
    // Given a disposable device with a previous proxy and unrelated CA.
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("wf-fixture");
    let config = dir.path().join("ios.json");
    let set = dir.path().join("set");
    let ca = dir.path().join("proxy.pem");
    let before = json!({"proxy": {"HTTPEnable": 0, "HTTPProxy": "previous.fixture", "HTTPPort": 2080}, "trusted": ["previous-ca"]});
    fs::write(&config, before.to_string()).unwrap();
    fs::write(&bin, IOS).unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o700)).unwrap();
    let env = [
        ("WF_IOS_HARNESS_BIN", bin.to_str().unwrap()),
        ("IOS_FIXTURE_STATE", config.to_str().unwrap()),
        ("XDG_STATE_HOME", dir.path().to_str().unwrap()),
        ("IOS_FIXTURE_SERVICE", if crash { "Wi-Fi" } else { SERVICE }),
    ];
    let service = if crash { "wifi" } else { SERVICE };
    let scope = ["--device", DEVICE, "--proxy-service", service, "--allow-host-proxy"];

    // When a managed recording changes proxy settings and installs its own public CA.
    let mut args = vec!["record", "--set", set.to_str().unwrap(), "--allow-host", "api.fixture.test", "--ca-out", ca.to_str().unwrap()];
    args.extend(scope);
    let mut proxy = Tool::start(dir.path(), &args, &env);
    let during = state(&config);
    assert_eq!(during["proxy"]["address"], proxy.addr.to_string());
    assert_eq!(during["trusted"].as_array().unwrap().len(), 2);

    let restore = || {
        let recovery_service = if crash { "Wi-Fi" } else { service };
        let out = Command::new(env!("CARGO_BIN_EXE_wf-mimic")).args([
            "mimic", "proxy", "restore", "--device", DEVICE,
            "--proxy-service", recovery_service, "--allow-host-proxy",
        ]).envs(env).output().unwrap();
        let result: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(out.status.success(), "{result}");
        result
    };
    if crash {
        drop(proxy);
        assert_eq!(state(&config), during);
        assert_eq!(restore()["restored"], true);
    } else {
        let stopped = mimic(&["stop", "--pid", &proxy.pid().to_string()], &[]);
        assert_eq!(stopped.code, 0, "{} {}", stopped.json, stopped.stderr);
        let result = proxy.wait();
        assert_eq!(result.code, 0, "{}", result.stdout);
        assert_eq!(result.json["device_session"]["restored"], true);
        assert_eq!(state(&config), before);

        // The same journal brackets replay and is cleared on natural exit.
        let mut replay_args = vec!["replay", set.to_str().unwrap(), "--allow-host", "api.fixture.test", "--ca-out", ca.to_str().unwrap(), "--duration", "1"];
        replay_args.extend(scope);
        let mut replay = Tool::start(dir.path(), &replay_args, &env);
        let active = state(&config);
        assert_eq!(active["proxy"]["address"], replay.addr.to_string());
        assert_ne!(active["trusted"], during["trusted"]);
        let ended = replay.wait();
        assert_eq!(ended.code, 0, "{}", ended.stdout);
        assert_eq!(ended.json["device_session"]["restored"], true);
    }
    // Then the previous state has been restored and another restore does nothing.
    assert_eq!(state(&config), before);
    assert_eq!(restore()["restored"], false);
}

#[test]
fn given_a_managed_proxy_when_killed_then_a_new_process_restores_the_device_from_disk() {
    exercise(true);
}

#[test]
fn given_a_managed_proxy_when_stopped_then_it_restores_the_device_automatically() {
    exercise(false);
}
