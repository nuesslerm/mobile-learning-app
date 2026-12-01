# Drive Conductor Desktop through RCA

## Goal

Use the production Conductor macOS app in a disposable local profile to create a workspace, create a chat, send a prompt, see a streamed reply, then reopen the chat and see its history. Record the equivalent journey against Conductor's native server first. Use the recording as the reference for an RCA mapper and run the same desktop journey against that mapper.

Start with one synthetic Git repository, one base branch, and one agent choice. Run the RCA executor on the same Mac as the desktop for the first journey so both can resolve fixture worktree paths. Use a scripted agent for deterministic captures and comparisons, then verify one real agent turn separately. Cloud workspaces and iOS Remote Control are outside this plan.

## 1. Make the browser-only journey repeatable

**Verified baseline.** With `mobile-learning-app` already imported, the existing browser daemon drove production Conductor 0.101.2 over CDP. It created Puebla from `origin/dev` at `aab5b8a5` and added a second chat tab. Git and the disposable Conductor database confirmed the results. Initial import used the native macOS folder picker. The trial used Conductor's native server and stopped at an empty composer. Prompt execution, Mimic replay, and the RCA mapper remain to be verified.

- Pin Conductor 0.101.2 and hash the production components used for the capture. Give the locally signed copy and native server separate disposable data directories and short temporary paths. Start the native server with an explicit environment, carry the startup bearer in memory, and stop every child on exit. Support `reference`, `replay`, and `mapper` modes via the native-server port handshake. Report Electron's loopback debugging endpoint separately from the Mimic or mapper listener.
- Prepare a signed-in disposable profile with a synthetic repository already imported and its base branch pinned. Initial import is a one-time fixture setup step. Document the native picker there. Keep the profile and its keychain private and publish only sanitized evidence from fixture runs. Begin the measured journey with the repository visible in Conductor.
- Reuse the browser daemon's existing Chrome DevTools Protocol (CDP) attachment and add an opt-in `wf browser test <script.lua> --cdp-endpoint <loopback-url>` mode. Attach to the existing Conductor renderer and use desktop input, screenshots, video, and the Lua runner's reports. Use selectors for visible controls and DOM bounds for popover options the harness snapshot omits. Wait for the expected visible state after each action and detach at the end. Run the same browser-only journey in reference, replay, and mapper modes.

## 2. Record and replay the reference

- Route the copied app's native connection through `wf mimic proxy record`. Capture short, separate scenarios for startup and opening an existing chat, workspace creation, chat creation and the first streamed turn, and reopening history. Start every scenario from a known fixture profile. Record each action's expected UI state and the corresponding requests, replies, pushed events, and channels.
- Teach Mimic to recognize Conductor's `invoke` and `response` envelopes using `cmd` and the numeric `id`. Correlate channel messages only where the capture establishes the relationship. Keep the existing cassette format and proxy commands. Normalize only observed run-specific values. Verify fixture hashes and scan the output for credentials, real paths, and canaries before publishing.
- Extend the capture checklist to look for SQL operations on the WebSocket. Identify which reads, writes, and push events are required to make a created workspace or chat visible. If a required operation occurs outside the captured connection, document the boundary and resolve how to observe it before declaring the journey captured.
- Replay the existing-chat scenario first. Stop the reference native server, run the copied desktop against Mimic, and require the fixture messages to appear, zero upstream dials, and zero mismatches. Repeat for the create-and-send scenarios and verify that clean shutdown does not count as a failed exchange.

## 3. Add the RCA mapper

- Use a loopback adapter beside RCA and the existing `agent-api-client`. Keep Conductor wire parsing and event projection in the adapter. Reuse RCA's registered workspace, worktree, thread, and turn APIs. Draw the final package tree before implementing the mapper.
- For the initial open-chat slice, translate the observed history and subscription commands to `thread.list`, `thread.get`, `thread.history`, and `thread.subscribe` as appropriate. Preserve the recorded reply envelopes and project RCA events into the event and channel shapes the app expects. Reconnect using the last delivered RCA event sequence and deduplicate on reconnect.
- Map the workspace creation journey to `worktree.create` on the fixture executor. Use the returned workspace ID, branch, and path for Conductor's local presentation. Verify which metadata writes the desktop needs before implementing that projection. RCA owns worktree creation, and a repeated request must resolve to the same mapped workspace.
- Map new chats to `thread.create` and prompt submission to `turn.start`. Store only the durable ID mapping needed to reopen a chat. Ensure a client retry cannot create a second turn for the same submission. Forward startup and local UI operations required by the fixture to the native server. For workspace and chat lifecycle commands, return an explicit unsupported response when a command is outside the mapped set. Test the routing boundary so the native server never starts a duplicate agent turn.

## 4. Verify and document

| Check | Evidence required |
| --- | --- |
| Browser-only creation | Start with the repository imported. Use only `wf browser` to select the target branch, create a workspace, and add a chat. Verify the worktree starts at the pinned commit and the workspace gains one chat. Publish the harness report and recording. |
| Reference conformance | Mimic verifies the recorded cassettes, replay completes with zero mismatches and upstream dials, and a deliberately changed reply produces a useful diff. |
| Mapper integration | Use a disposable `rca-service` and real `rca-exec` with a scripted agent. Use `wf mimic proxy check` for each supported interaction. Verify actual RCA worktree and thread IDs, one turn, ordered events, and reconnect behavior. |
| Desktop journey | The stock renderer in the copied app creates one RCA worktree and chat, shows the streamed response, and reopens that history after restart. Run one real agent turn separately and report its result separately from scripted conformance. |

Publish a desktop runbook beside the mobile runbooks with the pin, fixture setup, launcher modes, harness commands, record/replay/check steps, teardown, and links to reports. Record the exact coverage supported by the verified cassette. The first review milestone is the existing-chat replay. The delivery milestone is the complete create-and-send journey through RCA.

The expanded [chat window inventory](chat-window-inventory.md) tracks the remaining desktop parity actions and their reference evidence.

## References

- [Conductor workspace guide](https://www.conductor.build/docs/first-workspace) and [keyboard shortcuts](https://www.conductor.build/docs/reference/keyboard-shortcuts)
- [Electron automated testing](https://www.electronjs.org/docs/latest/tutorial/automated-testing)
- [Mobile record and replay runbook](../../runbooks/record-and-replay-a-mobile-run.md)
- [RCA service, executor, and mappers](../../solutions/architecture/rca-service-executor-and-mappers.md)
