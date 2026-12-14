# Tests that failed on 14 Dec without a code change

Owner rule (14 Dec): no flaky tests. A test fails only when something is wrong. Coverage moves down the ladder: flow tests (data-level doubles), integration tests with stable API mocks, and a few e2e happy paths per feature.

| Test | Failure seen | Cause | Decision |
| --- | --- | --- | --- |
| `wf-login` link tests (hosted) | two logins waited on one code | a pid file claimed empty then written; liveness by spawning `kill -0` | fixed in 2fce1df8b (race removed, not retried) |
| `rca` `local_services::start_forwards…` | `Text file busy` | the test exec'd a binary copy while a sibling thread's fork held it open for writing | fixed: the test retries the first exec on ETXTBSY; better: hard-link instead of copy (open) |
| `rca-exec` `software_keyboard_follows_the_focused_frame` | `Some(false)` where `Some(true)` | `focus_in` answered `Ok(false)` for an out-of-process frame it could not reach | errors now name the frame (a recurrence shows the cause); the real fix is a recorded-protocol double for the CDP focus lookup, no live browser |
| `crate-t3-serve` `live_preview_shows_a_changed_file_after_reload…` | failed in about half of earlier runs, none of the last three | needs a live browser, a dev server and a websocket frame diff in one test | replace with an integration test over a fake frame source; keep one browser happy path |
| browser `editor-settings` | `EditorActionToolbar` not on screen | the test scrolled the rail before it had laid out after the keyboard flag flipped | waits for the rail now; the behaviour (Done lowers the keyboard) belongs in a flow test |
| browser `run-error-line`, `console-run` | the "Line N" control stayed plain text, no mark | `errorJump.show` returned `missed` before the editor was ready; passes and fails on hand-written runs too | cover `show`/`showAgain` outcomes in a flow test with an editor double; drop the e2e assertions on the mark |
| Android `leetcode-native-case-python` | `adb: device offline` | the emulator dies while Pyodide runs beside the backends | cover running code in a flow test with a runner stub; keep Android for search/open/warm start |
| node `test:flow` `codingAgentGlass`, `AgentDock` | red in several full runs | in-flight skin work (not a flake: deterministic once the skin change lands) | stays with the skin work |

Next, for each row marked "replace": write the flow or integration test, then delete the e2e assertion in the same commit.

Open gate: a test that passes after a failure is flagged for root-causing instead of silently rerun (not built).
