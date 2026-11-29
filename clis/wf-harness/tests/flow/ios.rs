use crate::support::{MockReply, MockServer, SlotSandbox};
use serde_json::{json, Value};

#[test]
fn appium_lists_and_taps_with_the_existing_ios_selectors() {
    // Given a selected simulator whose Appium tree contains visible and hidden buttons.
    let sandbox = SlotSandbox::new("wf-ios-appium-");
    sandbox.file(
        "clis/wf-harness/src/ios/appium.py",
        include_str!("../../src/ios/appium.py"),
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
    assert_eq!(requests.iter().filter(|r| r.url == "/session").count(), 1);
    let gesture = requests
        .iter()
        .find(|r| r.url.ends_with("/actions"))
        .unwrap();
    let payload: Value = serde_json::from_str(&gesture.body).unwrap();
    assert_eq!(payload["actions"][0]["actions"][0]["x"], 25);
}
