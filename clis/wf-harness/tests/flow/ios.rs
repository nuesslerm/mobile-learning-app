use crate::support::{MockReply, MockServer, SlotSandbox};
use serde_json::{json, Value};

#[test]
fn ios_hierarchy_reports_the_empty_tree_from_a_cold_idb_companion() {
    // Given the zero-sized placeholder returned on a fresh simulator.
    let sandbox = SlotSandbox::new("wf-ios-empty-idb-");
    sandbox.file(
        "clis/wf-harness/src/infrastructure/ios/bridge.py",
        r#"import json, sys
for request in sys.stdin:
    print(json.dumps({"value": [{"role": None, "type": None, "frame": {"width": 0, "height": 0}}]}), flush=True)
"#,
    );

    // When the caller asks for the hierarchy.
    let run = sandbox.run(&["ios", "hierarchy", "--device", "fixture-sim", "--driver", "idb"], &[]);

    // Then the result explains the empty screen and points to the Appium driver.
    assert_eq!(run.exit_code, 1, "{}{}", run.stdout, run.stderr);
    let reply: Value = serde_json::from_str(run.stdout.trim()).unwrap();
    assert_eq!(reply["ok"], false);
    let error = reply["error"].as_str().unwrap();
    assert!(error.contains("idb returned an empty accessibility tree"), "{error}");
    assert!(error.contains("--driver appium"), "{error}");
}

#[test]
fn appium_lists_and_taps_with_the_existing_ios_selectors() {
    // Given a selected simulator whose Appium tree contains visible and hidden buttons.
    let sandbox = SlotSandbox::new("wf-ios-appium-");
    sandbox.file(
        "clis/wf-harness/src/infrastructure/ios/appium.py",
        include_str!("../../src/infrastructure/ios/appium.py"),
    );
    let service = MockServer::start(None);
    let url = format!("http://127.0.0.1:{}", service.port);
    let env = [
        ("WF_IOS_APPIUM_URL", url.as_str()),
        ("WF_IOS_DRIVER", "idb"),
    ];
    let xml = r#"<AppiumAUT><XCUIElementTypeButton name="demo" label="Demo" visible="true" x="5" y="10" width="40" height="20"/><XCUIElementTypeButton name="demo" label="Hidden" visible="false" x="5" y="10" width="40" height="20"/></AppiumAUT>"#;
    service.routes(&[
        (
            "POST /session",
            MockReply::json(200, json!({"value":{"sessionId":"fixture"}})),
        ),
        (
            "GET /session/fixture/source",
            MockReply::json(200, json!({"value":xml})),
        ),
        (
            "GET /session/fixture/window/rect",
            MockReply::json(200, json!({"value":{"width":100,"height":200}})),
        ),
        (
            "POST /session/fixture/execute/sync",
            MockReply::json(200, json!({"value":{"scale":3}})),
        ),
        (
            "POST /session/fixture/actions",
            MockReply::json(200, json!({"value":null})),
        ),
    ]);

    // When the CLI lists the screen and taps the discovered test ID, then reads the screen again.
    let options = ["--device", "fixture-sim", "--driver", "appium"];
    let command = |words: &[&str]| {
        let args = [["ios"].as_slice(), words, &options].concat();
        let run = sandbox.run(&args, &env);
        assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
        serde_json::from_str::<Value>(run.stdout.trim()).unwrap()["result"].clone()
    };
    let first = command(&["hierarchy"]);
    let tap = command(&["tap-on", "--id", "demo"]);
    let after = command(&["hierarchy"]);

    // Then the shared selector picks the visible element and all commands share one session.
    assert_eq!(first[0]["AXUniqueId"], "demo");
    assert_eq!(tap["x"], json!(25.0));
    assert_eq!(tap["y"], json!(20.0));
    assert_eq!(after, first);
    let requests = service.requests();
    let mut starts = requests.iter().filter(|r| r.url == "/session");
    let start: Value = serde_json::from_str(&starts.next().unwrap().body).unwrap();
    assert!(starts.next().is_none());
    assert_eq!(
        start["capabilities"]["alwaysMatch"]["appium:wdaLaunchTimeout"],
        150_000
    );
    let gesture = requests
        .iter()
        .find(|r| r.url.ends_with("/actions"))
        .unwrap();
    let payload: Value = serde_json::from_str(&gesture.body).unwrap();
    assert_eq!(payload["actions"][0]["actions"][0]["x"], 25);
}

#[test]
fn appium_finds_sized_views_that_xcuitest_marks_hidden() {
    // Given an Expo Go tree on Xcode 27, where XCUITest reports labelled views hidden, one of them half off screen.
    let sandbox = SlotSandbox::new("wf-ios-appium-hidden-");
    sandbox.file("clis/wf-harness/src/infrastructure/ios/appium.py", include_str!("../../src/infrastructure/ios/appium.py"));
    let service = MockServer::start(None);
    let url = format!("http://127.0.0.1:{}", service.port);
    let xml = r#"<AppiumAUT><XCUIElementTypeApplication name="Expo Go" label="Expo Go" visible="true" x="0" y="0" width="100" height="200"/><XCUIElementTypeOther name="" label="" visible="true" x="0" y="0" width="100" height="200"/><XCUIElementTypeButton name="" label="Open the agent. Agent idle" visible="false" x="-20" y="100" width="40" height="40"/><XCUIElementTypeOther name="" label="Gone" visible="false" x="0" y="0" width="0" height="0"/></AppiumAUT>"#;
    service.routes(&[
        ("POST /session", MockReply::json(200, json!({"value":{"sessionId":"fixture"}}))),
        ("GET /session/fixture/source", MockReply::json(200, json!({"value":xml}))),
        ("GET /session/fixture/window/rect", MockReply::json(200, json!({"value":{"width":100,"height":200}}))),
        ("POST /session/fixture/execute/sync", MockReply::json(200, json!({"value":{"scale":3}}))),
    ]);
    let options = ["--device", "fixture-sim", "--driver", "appium"];
    let element = |text: &str| {
        let run = sandbox.run(&[["ios", "get-element", "--text", text].as_slice(), &options].concat(), &[("WF_IOS_APPIUM_URL", url.as_str())]);
        assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
        serde_json::from_str::<Value>(run.stdout.trim()).unwrap()["result"].clone()
    };

    // When the CLI looks the sized button and the empty view up by their labels.
    let mascot = element("Open the agent.*");
    let gone = element("Gone");

    // Then the sized button is found with its on-screen part, and the empty view is not.
    assert_eq!(mascot["bounds"]["left"], json!(0));
    assert_eq!(mascot["bounds"]["right"], json!(20));
    assert_eq!(gone, Value::Null);
}

#[test]
fn appium_taps_an_observed_button_without_another_accessibility_tree() {
    // Given Appium can find the one visible and enabled button by exact name and label.
    let sandbox = SlotSandbox::new("wf-ios-appium-observed-");
    sandbox.file("clis/wf-harness/src/infrastructure/ios/appium.py", include_str!("../../src/infrastructure/ios/appium.py"));
    let service = MockServer::start(None);
    let url = format!("http://127.0.0.1:{}", service.port);
    service.routes(&[
        ("POST /session", MockReply::json(200, json!({"value":{"sessionId":"fixture"}}))),
        ("POST /session/fixture/elements", MockReply::json(200, json!({"value":[{"element-6066-11e4-a52e-4f735466cecf":"button"}]}))),
        ("POST /session/fixture/element/button/click", MockReply::json(200, json!({"value":null}))),
    ]);

    // When the caller taps the button from its last observation.
    let run = sandbox.run(&["ios", "tap-button", "--name", "fixture-id", "--label", "Fixture", "--device", "fixture-sim", "--driver", "appium"],
                          &[("WF_IOS_APPIUM_URL", &url)]);

    // Then Appium checks the exact target and clicks it without pulling a second tree.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let reply: Value = serde_json::from_str(run.stdout.trim()).unwrap();
    assert_eq!(reply["result"]["tapped"], true);
    let calls = service.requests();
    assert_eq!(calls.iter().map(|call| call.url.as_str()).collect::<Vec<_>>(),
               ["/session", "/session/fixture/elements", "/session/fixture/element/button/click"]);
    let predicate: Value = serde_json::from_str(&calls[1].body).unwrap();
    assert_eq!(predicate["value"], "type == 'XCUIElementTypeButton' AND name == \"fixture-id\" AND label == \"Fixture\" AND visible == 1 AND enabled == 1");
}

#[test]
fn appium_starts_a_new_session_when_the_saved_one_lost_its_simulator() {
    // Given a saved Appium session whose WebDriverAgent died when the simulator rebooted.
    let sandbox = SlotSandbox::new("wf-ios-appium-rebooted-");
    sandbox.file("clis/wf-harness/src/infrastructure/ios/appium.py", include_str!("../../src/infrastructure/ios/appium.py"));
    let temp = sandbox.file("runner-temp/.keep", "");
    let temp = std::path::Path::new(&temp).parent().unwrap().display().to_string();
    let service = MockServer::start(None);
    let url = format!("http://127.0.0.1:{}", service.port);
    let env = [("WF_IOS_APPIUM_URL", url.as_str()), ("WF_TEMP_DIR", temp.as_str())];
    let press = ["ios", "press-key", "Ctrl+End", "--device", "rebooted-sim", "--driver", "appium"];
    service.routes(&[
        ("POST /session", MockReply::json(200, json!({"value":{"sessionId":"before"}}))),
        ("POST /session/before/execute/sync", MockReply::json(200, json!({"value":true}))),
    ]);
    assert_eq!(sandbox.run(&press, &env).exit_code, 0);
    service.clear();
    service.routes(&[
        ("POST /session", MockReply::json(200, json!({"value":{"sessionId":"after"}}))),
        ("POST /session/before/execute/sync", MockReply::json(500, json!({"value":{"error":"unknown error",
            "message":"Could not proxy command to the remote server. Original error: connect ECONNREFUSED 127.0.0.1:8100"}}))),
        ("POST /session/after/execute/sync", MockReply::json(200, json!({"value":true}))),
    ]);

    // When the next command runs.
    let run = sandbox.run(&press, &env);

    // Then it starts a new session and the command goes through on it.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let calls = service.requests();
    let urls: Vec<&str> = calls.iter().map(|call| call.url.as_str()).collect();
    assert_eq!(urls[..2], ["/session/before/execute/sync", "/session"]);
    assert!(urls[2..].iter().all(|url| *url == "/session/after/execute/sync"), "{urls:?}");
}

#[test]
fn appium_sends_ios_shortcuts_as_keyboard_events() {
    // Given a focused field and a visible keyboard on a selected Appium simulator.
    let sandbox = SlotSandbox::new("wf-ios-appium-keys-");
    sandbox.file(
        "clis/wf-harness/src/infrastructure/ios/appium.py",
        include_str!("../../src/infrastructure/ios/appium.py"),
    );
    let service = MockServer::start(None);
    let url = format!("http://127.0.0.1:{}", service.port);
    service.routes(&[
        (
            "POST /session",
            MockReply::json(200, json!({"value":{"sessionId":"keyboard"}})),
        ),
        (
            "POST /session/keyboard/execute/sync",
            MockReply::json(200, json!({"value":true})),
        ),
    ]);

    // When a script or caller asks to move the caret to the end.
    let run = sandbox.run(
        &[
            "ios",
            "press-key",
            "Ctrl+End",
            "--device",
            "keyboard-sim",
            "--driver",
            "appium",
        ],
        &[("WF_IOS_APPIUM_URL", &url)],
    );

    // Then Appium receives the native key and command modifier instead of typed characters.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let requests = service.requests();
    let event: Value = serde_json::from_str(&requests.last().unwrap().body).unwrap();
    assert_eq!(
        event,
        json!({"script":"mobile: keys","args":[{"keys":[{"key":"XCUIKeyboardKeyDownArrow","modifierFlags":16}]}]})
    );
}

#[test]
fn direct_appium_commands_finish_the_same_screen_recording() {
    // Given a selected Appium device and a recorder that belongs to its session.
    let sandbox = SlotSandbox::new("wf-ios-appium-recording-");
    sandbox.file("clis/wf-harness/src/infrastructure/ios/appium.py", include_str!("../../src/infrastructure/ios/appium.py"));
    sandbox.stub("xcrun", "exit 0");
    let temp = sandbox.file("runner-temp/.keep", "");
    let temp = std::path::Path::new(&temp).parent().unwrap().display().to_string();
    let video = sandbox.repo.join("clip.mp4");
    let service = MockServer::start(None);
    let url = format!("http://127.0.0.1:{}", service.port);
    let env = [("WF_IOS_APPIUM_URL", url.as_str()), ("WF_TEMP_DIR", temp.as_str())];
    service.queue(
        vec![
            MockReply::json(200, json!({"value":{"sessionId":"fixture"}})),
            MockReply::json(200, json!({"value":null})),
            MockReply::json(200, json!({"value":{"uuid":"clip"}})),
            MockReply::json(200, json!({"value":{"uuid":"clip"}})),
            MockReply::json(200, json!({"value":{"uuid":"another-clip"}})),
            MockReply::json(200, json!({"value":{"uuid":"clip"}})),
            MockReply::json(200, json!({"value":{"uuid":"clip","payload":"dmlkZW8="}})),
        ],
        false,
    );
    let options = ["--device", "fixture-sim", "--driver", "appium"];

    // When separate CLI invocations start and stop the clip.
    let start_args = [["ios", "start-recording", video.to_str().unwrap()].as_slice(), &options].concat();
    let stop_args = [["ios", "stop-recording"].as_slice(), &options].concat();
    let start = sandbox.run(&start_args, &env);
    assert_eq!(start.exit_code, 0, "{}{}", start.stdout, start.stderr);
    let duplicate = sandbox.run(&start_args, &env);
    assert_eq!(duplicate.exit_code, 1, "{}{}", duplicate.stdout, duplicate.stderr);
    assert!(duplicate.stdout.contains("already recording"));
    let wrong = sandbox.run(&stop_args, &env);
    assert_eq!(wrong.exit_code, 1, "{}{}", wrong.stdout, wrong.stderr);
    assert!(wrong.stdout.contains("no longer active"));
    let stop = sandbox.run(&stop_args, &env);

    // Then the second command finishes the first command's media in the same Appium session.
    assert_eq!(stop.exit_code, 0, "{}{}", stop.stdout, stop.stderr);
    assert_eq!(std::fs::read(video).unwrap(), b"video");
    let requests = service.requests();
    assert_eq!(requests.iter().filter(|request| request.url == "/session").count(), 1);
    let methods: Vec<_> = requests[1..].iter().map(|request| {
        serde_json::from_str::<Value>(&request.body).unwrap()["script"].as_str().unwrap().to_owned()
    }).collect();
    assert_eq!(methods, ["mobile: getXCTestScreenRecordingInfo", "mobile: startXCTestScreenRecording",
                         "mobile: getXCTestScreenRecordingInfo", "mobile: getXCTestScreenRecordingInfo",
                         "mobile: getXCTestScreenRecordingInfo", "mobile: stopXCTestScreenRecording"]);
}

#[test]
fn a_timed_out_ios_run_finalizes_its_recording() {
    // Given an iOS recorder that finalizes its file when it receives SIGINT.
    let sandbox = SlotSandbox::new("wf-ios-stop-recording-");
    sandbox.stub(
        "xcrun",
        r#"trap 'printf "%s" "saved recording" > "$6"; exit 0' INT
printf "%s\n" "$$" > recorder.pid
while :; do sleep 0.05; done"#,
    );
    let script = sandbox.file(
        "stop.lua",
        r#"for _ = 1, 100 do
    local pid_file = io.open("recorder.pid")
    if pid_file then
        local recorder = pid_file:read("*number")
        pid_file:close()
        if recorder then
            assert(os.execute("kill -TERM " .. recorder .. "; kill -TERM $PPID"))
            sleep_ms(30000)
        end
    end
    sleep_ms(50)
end
error("recorder never started")"#,
    );

    // When the timeout signals both the recorder and the test process.
    let run = sandbox.run(
        &["ios", "test", &script, "--device", "fixture-ios", "--test-output-dir", "result"],
        &[],
    );

    // Then the stopped test has a report and its recorder has finished.
    assert_eq!(run.exit_code, 124, "{}{}", run.stdout, run.stderr);
    let result = sandbox.repo.join("result");
    let report: Value =
        serde_json::from_slice(&std::fs::read(result.join("report.json")).unwrap()).unwrap();
    assert!(report["message"].as_str().unwrap().contains("SIGTERM received"));
    assert_eq!(std::fs::read(result.join("run.mp4")).unwrap(), b"saved recording");
    assert_eq!(report["recordings"].as_array().unwrap().len(), 1);
}

#[test]
fn prepare_ios_boots_a_named_simulator_that_is_shut_down() {
    // Given a local iPhone 17 simulator with Expo Go that is shut down, as after `--stop-automation --shutdown`.
    let sandbox = SlotSandbox::new("wf-ios-prepare-boot-");
    let entry = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ios_simulator.py");
    sandbox.file("clis/wf-harness/ios_simulator.py", std::fs::read(entry).unwrap());
    let app = sandbox.file(
        "Exponent.app/Info.plist",
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>58.0.7</string></dict></plist>"#,
    );
    let app = std::path::Path::new(&app).parent().unwrap().display().to_string();
    sandbox.stub(
        "xcrun",
        &format!(
            r#"echo "$*" >> "$(dirname "$0")/xcrun.log"
state=Shutdown; [ -f "$(dirname "$0")/booted" ] && state=Booted
case "$2" in
  list) printf '{{"devices":{{"com.apple.CoreSimulator.SimRuntime.iOS-27-0":[{{"udid":"local-sim","name":"agent","state":"%s","deviceTypeIdentifier":"com.apple.CoreSimulator.SimDeviceType.iPhone-17"}}]}}}}' "$state" ;;
  boot) touch "$(dirname "$0")/booted" ;;
  get_app_container) echo "{app}" ;;
esac"#
        ),
    );
    sandbox.stub("xcodebuild", "echo 'Xcode 27.0'");

    // When the simulator is prepared by its UDID.
    let run = sandbox.run(&["test", "prepare-ios", "--device", "local-sim"], &[("WF_USAGE", "off")]);

    // Then it is booted once and its manifest is printed.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    assert_eq!(sandbox.calls("xcrun").iter().filter(|c| c.starts_with("simctl boot ")).count(), 1);
    assert!(run.stdout.contains(r#""udid": "local-sim""#), "{}", run.stdout);
}

#[test]
fn prepare_ios_switches_reduce_motion_on_a_named_simulator() {
    // Given a local simulator.
    let sandbox = SlotSandbox::new("wf-ios-reduce-motion-");
    let entry = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ios_simulator.py");
    sandbox.file("clis/wf-harness/ios_simulator.py", std::fs::read(entry).unwrap());
    sandbox.stub("xcrun", r#"echo "$*" >> "$(dirname "$0")/xcrun.log""#);

    // When Reduce Motion is switched on.
    let run = sandbox.run(&["test", "prepare-ios", "--device", "local-sim", "--reduce-motion", "on"], &[("WF_USAGE", "off")]);

    // Then the simulator's accessibility setting is written and the answer says so.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    assert_eq!(sandbox.calls("xcrun"), ["simctl spawn local-sim defaults write com.apple.Accessibility ReduceMotionEnabled -bool true"]);
    let reply: Value = serde_json::from_str(run.stdout.trim()).unwrap();
    assert_eq!(reply, json!({"device": "local-sim", "reduceMotion": true}));
}

#[test]
fn given_a_simulator_when_its_status_bar_is_fixed_and_released_then_the_clock_stands_still_and_runs_again() {
    // Given the Python entry of the simulator commands and a recorded simulator tool.
    let sandbox = SlotSandbox::new("wf-ios-status-bar-");
    let entry = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ios_simulator.py");
    sandbox.file("clis/wf-harness/ios_simulator.py", std::fs::read(entry).unwrap());
    sandbox.stub("xcrun", r#"echo "$*" >> "$(dirname "$0")/xcrun.log""#);

    // When the status bar is fixed and then released.
    let replies = ["fixed", "live"].map(|bar| {
        let run = sandbox.run(&["test", "prepare-ios", "--device", "local-sim", "--status-bar", bar], &[("WF_USAGE", "off")]);
        assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
        serde_json::from_str::<Value>(run.stdout.trim()).unwrap()
    });

    // Then the clock is set to one moment first and cleared after, and each answer names the state.
    assert_eq!(
        sandbox.calls("xcrun"),
        [
            "simctl status_bar local-sim override --time 9:41 --dataNetwork wifi --wifiBars 3 --cellularBars 4 --batteryState charged --batteryLevel 100",
            "simctl status_bar local-sim clear",
        ]
    );
    assert_eq!(replies, ["fixed", "live"].map(|bar| json!({"device": "local-sim", "statusBar": bar})));
}

#[test]
fn given_an_emulator_where_the_desktops_port_number_is_taken_when_the_phone_is_to_pair_then_the_link_names_a_port_the_emulator_picked() {
    // Given a desktop on the runner, and an emulator on which that port number is in use.
    let sandbox = SlotSandbox::new("wf-android-paired-desktop-");
    let entry = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ios_simulator.py");
    sandbox.file("clis/wf-harness/ios_simulator.py", std::fs::read(entry).unwrap());
    sandbox.stub("adb", r#"echo "$*" >> "$(dirname "$0")/adb.log"; [ "$4" = tcp:0 ] && echo 41007 && exit; echo "adb: error: cannot bind listener: Address already in use" >&2; exit 1"#);
    sandbox.stub("mint", r#"echo "{\"url\":\"$2/pair#token=abc\"}""#);
    let desktop = json!({"name": "agent-desktop", "url": "http://127.0.0.1:39085", "port": 39085, "mint": sandbox.bin_dir.join("mint").display().to_string(), "reply": "Hello"});
    sandbox.file(".agents/tmp/e2e-backends/backends.json", json!({"backends": [desktop]}).to_string());

    // When the case that pairs with the desktop asks for its link.
    let ask = "import argparse, json, ios_simulator\nprint(json.dumps(ios_simulator.paired_desktop(argparse.Namespace(command=['case=paired'], platform='android', device='emulator-5554'))))";
    let run = std::process::Command::new("python3")
        .args(["-B", "-c", ask])
        .current_dir(sandbox.repo.join("clis/wf-harness"))
        .env("PATH", format!("{}:{}", sandbox.bin_dir.display(), std::env::var("PATH").unwrap()))
        .output()
        .unwrap();

    // Then the emulator's own port is sent on to the desktop's, and the link names the emulator's.
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(sandbox.calls("adb"), ["-s emulator-5554 reverse tcp:0 tcp:39085"]);
    let flags: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(flags, json!(["--env", "pair_url=http://127.0.0.1:41007/pair#token=abc", "--env", "reply=Hello"]));
}

#[test]
fn given_the_ios_simulator_entry_when_it_names_a_source_folder_then_that_folder_exists_in_the_crate() {
    // Given the Python entry the CI step `wf test prepare-ios --stop-automation` runs, which adds crate folders to its import path
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(crate_dir.join("ios_simulator.py")).unwrap();

    // When every quoted `src/...` path in it is looked up
    let missing: Vec<&str> = text
        .split('"')
        .filter(|s| s.starts_with("src/") && !s.contains(' '))
        .filter(|s| !crate_dir.join(s).exists())
        .collect();

    // Then none is missing: a moved folder fails here and not on the simulator runner after the tests passed
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn given_the_ios_network_entry_when_started_from_another_directory_then_the_proxy_commands_load() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = std::process::Command::new("python3")
        .args(["-I", "-B"])
        .arg(crate_dir.join("src/infrastructure/ios/device_network.py"))
        .args(["proxy", "--help"])
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap();

    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert!(String::from_utf8_lossy(&result.stdout).contains("{setup,get,set,restore}"));
}

#[test]
fn given_managed_proxy_setup_when_a_session_ends_then_only_its_saved_settings_can_be_restored() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/infrastructure/ios/managed_proxy.py");
    let test = r#"
from pathlib import Path
import runpy, sys, tempfile
handle = runpy.run_path(sys.argv[1])["handle"]
previous = {"HTTPProxy": "old.fixture", "HTTPPort": 8080, "HTTPEnable": 1}
current = previous
def configure(service, new=None):
    global current
    assert service == "Wi-Fi"
    if new is not None:
        current = new
    return current
def rejects(request):
    try:
        handle(request, "Wi-Fi", journal, configure)
    except ValueError:
        return
    raise AssertionError("an invalid proxy change was accepted")
with tempfile.TemporaryDirectory() as work:
    journal = Path(work) / "restore.json"
    owner = {"service": "Wi-Fi", "session": "a" * 64}
    # Given an existing network snapshot, reserve the service and set loopback.
    rejects(dict(owner, action="set", address="192.0.2.1:8080"))
    rejects(dict(owner, action="set", address="127.0.0.1:8080", service="Ethernet"))
    active = handle(dict(owner, action="set", address="127.0.0.1:9001"), "Wi-Fi", journal, configure)
    assert active["HTTPPort"] == active["HTTPSPort"] == 9001 and journal.is_file()
    # When a different session or a caller-provided snapshot tries to restore.
    rejects(dict(owner, action="restore", session="b" * 64))
    rejects(dict(owner, action="restore", snapshot={"HTTPProxy": "other.fixture"}))
    assert current == active and journal.is_file()
    # Then only the owning session can recover the exact saved values.
    assert handle(dict(owner, action="restore"), "Wi-Fi", journal, configure)["restored"]
    assert current == previous and not journal.exists()
    assert not handle(dict(owner, action="restore"), "Wi-Fi", journal, configure)["restored"]
"#;
    let result = std::process::Command::new("python3")
        .args(["-I", "-B", "-c", test])
        .arg(source)
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn given_combined_mimic_setup_when_requested_then_both_installers_use_one_sudo_invocation() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/infrastructure/ios/device_network.py");
    let test = r#"
from argparse import Namespace
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import runpy, subprocess, sys
from unittest.mock import patch

setup = runpy.run_path(sys.argv[1])["setup"]
args = Namespace(service="Wi-Fi", noninteractive=True, transparent_helper_source="transparent fixture")
preview = StringIO()
def authorize(command):
    assert "Managed simulator proxy on 'Wi-Fi'" in preview.getvalue()
    assert "Transparent desktop proxy" in preview.getvalue()
    return subprocess.CompletedProcess(command, 0)
with patch.object(subprocess, "run", side_effect=authorize) as run, redirect_stderr(preview):
    assert setup(args) == 0
    run.assert_called_once()
    command = run.call_args.args[0]
    assert command[:5] == ["/usr/bin/sudo", "-n", "/usr/bin/python3", "-I", "-c"]
    assert command[6:8] == ["--install", "Wi-Fi"]
    assert "def handle(" in command[8] and "func networkProxy(" in command[9]
    assert command[10:] == ["transparent fixture"]

import json, os, stat, tempfile
from pathlib import Path
from types import SimpleNamespace
installer = runpy.run_path(str(Path(sys.argv[1]).with_name("managed_proxy.py")))["main"]
with tempfile.TemporaryDirectory() as work:
    # Drive the elevated program with a private stand-in for its root-owned state directory.
    class State:
        def mkdir(self, **options):
            pass
        def lstat(self):
            return SimpleNamespace(st_mode=stat.S_IFDIR | 0o700, st_uid=0)
        def __truediv__(self, path):
            return Path(work) / path

    out = StringIO()
    trace = StringIO()
    with patch.dict(installer.__globals__, {"STATE": State(), "settings": lambda name: None}), \
         patch.dict(os.environ, {"SUDO_USER": "fixture"}), patch.object(os, "geteuid", return_value=0), \
         patch.object(sys, "platform", "darwin"), patch.object(sys, "argv", ["-c", *command[6:]]), \
         patch.object(subprocess, "run") as run, redirect_stdout(out), redirect_stderr(trace):
        with patch.dict(installer.__globals__, {"install_file": lambda *args: None}):
            installer()
        run.assert_called_once()
        assert run.call_args.args[0] == [
            "/usr/bin/python3", "-I", "-c", "transparent fixture", "--install", "transparent fixture"
        ]
    assert "Validated and installed /private/etc/sudoers.d/wf-mimic-ios-proxy" in trace.getvalue()
    assert "fixture ALL=(root) NOPASSWD: /usr/bin/python3 -I /Library/PrivilegedHelperTools/wf-mimic-ios-proxy.py" in trace.getvalue()
    assert json.loads(out.getvalue()) == {
        "schema": "mimic-setup/1", "ok": True, "service": "Wi-Fi", "transparent": True, "managed_proxy": True,
    }
"#;
    let result = std::process::Command::new("python3")
        .args(["-I", "-B", "-c", test])
        .arg(source)
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}
