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
| `rca-exec` `browser::…closed_or_reaped…` | `Connection refused` panic | `page_targets` unwrapped the DevTools connect; a closed browser, the outcome awaited, refuses it | fixed in 43b55e6b2: a refused connection counts as 0 targets |
| `rca-exec` `preview::…cannot_succeed…` | `Address already in use` | `free_port` probes then releases a port; a foreign process took it before the test bound it (binding port 0 is outside preview's 3000-9999) | fixed in ffef13f73: bind a `free_port` in a retry loop and hold it |
| browser `js-local-run` | `ConsoleResultStdout` not on screen after 15 swipes | the wait for `Accepted` was met by the previous run's verdict, so the swipe ran before this run's result | fixed in bca31453e: wait for this run's `run_end` log event |
| Android `tamil-native` `typed` | `TamilCheck` tap timed out after 10 s | the CI emulator took 10.8 s to settle after the keyboard closed; passed one run earlier | moved to `candidates:` in a2efc0805; `tamilLessons.flow.test.tsx` covers the typed answer |
| `rca-exec` `contracts::every_recorded_exchange…` (run 52993731247) | `cli_detect` answered `Text file busy` | the test wrote a stub program and the executor started it while a sibling test's fork held it open for writing | fixed: every stub of the suite is written by a child process (`executable`) |

Next, for each row marked "replace": write the flow or integration test, then delete the e2e assertion in the same commit.

Gate (070e6ed73): a test that passes after failing earlier in the same job is recorded as `flaky` and fails its stage. Unit-tested only; it does not see a pass-after-fail across runs.
