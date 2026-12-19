use crate::browser_support::{parse, Attached};
use serde_json::json;

#[test]
fn given_a_desktop_drag_when_lua_releases_over_the_target_then_the_page_and_recording_see_it() {
    // Given a mouse source and a drop target that starts ignoring pointer events.
    let page = r#"<!doctype html><style>
      button, output { position: absolute; width: 60px; height: 40px; }
      button { left: 20px; top: 20px; }
      output { left: 110px; top: 80px; pointer-events: none; }
      output.ready { pointer-events: auto; }
      </style><button data-testid="source">Source</button><output data-testid="target">Waiting</output>
      <script>
      const target = document.querySelector("output");
      document.querySelector("button").onpointerdown = event => {
        if (event.isTrusted && event.pointerType === "mouse" && event.buttons === 1) target.classList.add("ready");
      };
      target.onpointerup = event => {
        if (event.isTrusted && event.pointerType === "mouse" && target.classList.contains("ready"))
          target.textContent = "Dropped";
      };
      </script>"#;
    let s = Attached::start();
    let html = s.repo.join("drag.html");
    std::fs::write(&html, page).unwrap();
    let script = s.repo.join("drag.lua");

    // When the Lua journey drags from the source to the target.
    std::fs::write(&script, format!("device:open_link('file://{}')\ndevice:assert_visible({{id='source'}})\ndevice:drag('50,40', '140,100')\ndevice:assert_visible({{id='target', text='Dropped'}})", html.display())).unwrap();
    let run = s.wf(&["test", script.to_str().unwrap(), "--cdp-endpoint", &s.endpoint, "--test-output-dir", "rec"]);

    // Then the real page accepts it and the video input trace records the gesture.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let inputs = std::fs::read_to_string(s.repo.join("rec/run.inputs.jsonl")).unwrap();
    assert!(inputs.lines().map(parse).any(|event| event["kind"] == "drag"
        && event["from"] == json!({"x":50.0,"y":40.0})
        && event["to"] == json!({"x":140.0,"y":100.0})), "{inputs}");
}

#[test]
fn given_a_focused_page_when_control_command_two_is_pressed_then_the_shortcut_is_recorded() {
    // Given a page that listens for the loadout shortcut.
    let page = r#"<!doctype html><button data-testid="model">Sol</button>
        <script>
        document.addEventListener("keyup", event => {
            if (event.isTrusted && event.ctrlKey && event.metaKey && event.code === "Digit2" && event.key === "2")
                document.querySelector("button").textContent = "Terra";
        });
        </script>"#;
    let s = Attached::start();
    let html = s.repo.join("loadout.html");
    std::fs::write(&html, page).unwrap();
    let script = s.repo.join("shortcut.lua");

    // When the shortcut is sent with focus on the page button.
    let journey = r#"
        device:tap_on({id='model'})
        device:press_key('Ctrl+Meta+2')
        device:assert_visible({id='model', text='Terra'})
    "#;
    std::fs::write(&script, format!("device:open_link('file://{}')\n{journey}", html.display())).unwrap();
    let run = s.wf(&["test", script.to_str().unwrap(), "--cdp-endpoint", &s.endpoint, "--test-output-dir", "rec"]);

    // Then the page receives the shortcut and the input trace records it.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let inputs = std::fs::read_to_string(s.repo.join("rec/run.inputs.jsonl")).unwrap();
    assert!(inputs.lines().map(parse).any(|event| event["kind"] == "press" && event["key"] == "Control+Meta+2"), "{inputs}");
}

#[test]
fn given_a_focused_editor_when_shift_enter_is_pressed_then_the_browser_inserts_a_newline() {
    // Given an editor that marks a trusted Shift-Enter key event.
    let page = r#"<!doctype html><textarea data-testid="draft"></textarea>
        <p data-testid="status">Waiting</p><script>
        const draft = document.querySelector("textarea");
        const status = document.querySelector("p");
        draft.addEventListener("keydown", event => {
            if (event.isTrusted && event.shiftKey && event.key === "Enter")
                status.textContent = "Shift Enter";
        });
        draft.addEventListener("input", () => {
            if (status.textContent === "Shift Enter" && draft.value === "First\nSecond")
                status.textContent = "Two lines";
        });
        </script>"#;
    let s = Attached::start();
    let html = s.repo.join("draft.html");
    std::fs::write(&html, page).unwrap();
    let script = s.repo.join("draft.lua");

    // When the user types two lines separated by Shift-Enter.
    let journey = r#"
        device:tap_on({id='draft'})
        device:input_text('First')
        device:press_key('Shift+Enter')
        device:input_text('Second')
        device:assert_visible({id='status', text='Two lines'})
    "#;
    std::fs::write(&script, format!("device:open_link('file://{}')\n{journey}", html.display())).unwrap();
    let run = s.wf(&["test", script.to_str().unwrap(), "--cdp-endpoint", &s.endpoint, "--test-output-dir", "rec"]);

    // Then the shortcut is recorded and the browser holds both lines.
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
    let inputs = std::fs::read_to_string(s.repo.join("rec/run.inputs.jsonl")).unwrap();
    assert!(inputs.lines().map(parse).any(|event| event["kind"] == "press" && event["key"] == "Shift+Enter"), "{inputs}");
}

#[test]
fn given_a_focused_page_when_find_and_escape_are_pressed_then_search_opens_and_closes() {
    let page = r#"<!doctype html><button data-testid="transcript">Chat history</button>
        <input hidden data-testid="find" placeholder="Find in messages">
        <script>
        const find = document.querySelector('input');
        document.addEventListener('keydown', event => {
            if (event.metaKey && event.key === 'f') {
                event.preventDefault();
                find.hidden = false;
                find.focus();
            }
            if (event.metaKey && event.code === 'KeyG' && event.isTrusted) {
                event.preventDefault();
                document.querySelector('button').textContent = event.shiftKey ? 'Previous match' : 'Next match';
            }
            if (event.key === 'Escape' && find.value === 'segment') find.hidden = true;
        });
        </script>"#;
    let s = Attached::start();
    let html = s.repo.join("history.html");
    std::fs::write(&html, page).unwrap();
    let script = s.repo.join("find.lua");
    let journey = r#"
        device:tap_on({id='transcript'})
        device:press_key('Meta+F')
        device:assert_visible({id='find'})
        device:input_text('segment')
        device:tap_on({id='transcript'})
        device:press_key('Meta+Shift+G')
        device:assert_visible({text='Previous match'})
        device:press_key('Meta+G')
        device:assert_visible({text='Next match'})
        device:press_key('Escape')
        device:assert_not_visible({id='find'})
        device:assert_visible({id='transcript'})
    "#;
    std::fs::write(&script, format!("device:open_link('file://{}')\n{journey}", html.display())).unwrap();
    let run = s.wf(&["test", script.to_str().unwrap(), "--cdp-endpoint", &s.endpoint, "--test-output-dir", "rec"]);
    assert_eq!(run.exit_code, 0, "{}{}", run.stdout, run.stderr);
}
