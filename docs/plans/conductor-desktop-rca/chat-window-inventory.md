# Conductor Desktop chat window inventory

The reference is the stock Conductor 0.101.2 renderer and native companion running offscreen against a fresh synthetic workspace. The first fixture uses the local Codex chat with GPT-5.6 Sol. Each observed row records a reference result. Parity coverage also requires a replay verdict, a mapper verdict, and any corresponding RCA effect. Keep an action open until it has those results or a demonstrated renderer-only path.

## Reference observations

Use the [offscreen fixture runbook](../../runbooks/test-an-electron-app-offscreen.md#run-the-pinned-conductor-smoke) and run [chat-window.lua](../../../clis/mimic/cli/tests/fixtures/conductor/chat-window.lua) from the repository root. Start with the synthetic repository imported, no fixture workspaces open and the `fixture-target` branch available. Use [workspace-chat.js](../../../clis/mimic/cli/tests/fixtures/conductor/workspace-chat.js) as the renderer preparation script. For a cassette, record against the native companion first and verify the pin, rules and corpus with `wf mimic verify <set> --files`.

| Test ID | Action and precondition | Stock result | Observed boundary | Reference run |
| --- | --- | --- | --- | --- |
| tab-create | Click the add control in a workspace with one idle chat | The same workspace shows two tabs and the new composer is ready | Native session creation. The existing mapper route creates the matching RCA thread. | `run-7098dcd682c8fbe8` |
| tab-switch | Click between two idle chats with a draft only in the second | The draft is absent in the first chat and returns in the second | The renderer displays the draft. Native workspace state records the active chat. The draft persistence boundary still needs proof. | `run-7098dcd682c8fbe8` |
| tab-close | Click the close control on the active second idle chat | The second tab disappears and the first composer remains available | The native session update writes `sessions.closed_at`. Verify the mapper's thread and history behavior in C4. | `run-52eeeb7af87567d4` |
| tab-reopen | Select the recently closed item in the tab strip history popover | The same tab returns and the popover closes | Native session writes `is_hidden = 0` and clears `closed_at`. Verify the original RCA thread and transcript for a populated chat in C4. | `run-c0c5c5097876122f` |
| transcript-fork-tab | Open the assistant message menu in a completed Codex chat and choose Fork to new tab | A new composer has a removable transcript attachment. The original tab retains its messages. | The native trace inserts a session and calls `materialize_local_path_attachment`. Verify the destination RCA thread and attachment in C4. | `run-2360a6d2e6a655b3` |
| transcript-fork-workspace | Choose Fork to new workspace after a scripted Codex turn changes a file and Git confirms the end checkpoint ref exists | The destination reaches ready, restores the file and shows a transcript attachment. Switching back shows the original transcript. | Native inserts a workspace, creates its worktree and restores the checkpoint through the bundled checkpointer. Verify the destination worktree and thread through RCA in C4 and C7. | `run-9d3d4e14bb49d73c` |
| transcript-fork-missing-checkpoint | Choose Fork to new workspace for a fixture message whose end checkpoint is absent | The renderer reports that the checkpoint could not be found and keeps the original transcript selected. | The native Git probe returns code 1 for the end ref. | `run-2702e921a13aec25` |
| composer-effort | Open the idle Codex model menu and select Medium under Effort | The label changes from GPT-5.6 Sol High to GPT-5.6 Sol Medium | The native session writes `codex_thinking_level = medium`. RCA consumes the selected effort when a turn starts. | `run-d125d40a80827ad0` |
| composer-plan | Open the composer add menu and select Plan mode | The menu closes and the composer changes its styling | The native session writes `permission_mode = plan`. The RCA turn effect still needs proof. | `run-746afeb7871caa57` |
| composer-menus | Open the idle model, add, and context controls | The model menu shows Fast and Effort. The add menu shows Add attachment, Plan mode and Link workspaces. The context popover shows Context and Usage. | Renderer presentation observed. Follow each action through its own boundary before assigning mapper coverage. | `run-aa562dad701f8c51` |
| composer-slash | Type `/` in an empty idle Codex composer, then type `goal` | The command list narrows to the Goal entry. The composer stays unsent. | Renderer picker behavior observed. Verify command submission and goal state separately. | `run-8e10886ab209290d` |

The combined reference case passed in 14.1 seconds (one run, `run-c0c5c5097876122f`). Its cassette passed pin, rules and corpus checks. The first combined offline run stopped before opening the second tab (eight mismatches, zero upstream connections, `run-9ea6cc084eb1cbe2`). Its first mismatch was the native shell command in `args.command` and `args.resourceCommand`. Normalize the observed fixture variation and require a clean replay before using this set for mapper conformance.

An existing-workspace trial used a disposable profile with one empty Codex session and a checkout whose local branch, tracked remote branch and workspace record shared the same ref in record and replay. Every renderer assertion passed in the stock run (`run-840d22aa4b45ee90`) and offline renderer (`run-2360d1b0d9724e46`). The draft check waits for the text before switching tabs. History accepts both “just now” and an elapsed age. The revised fresh-workspace stock case also passed (`run-45a578c21c7c6fed`).

The first fixed-workspace replay reported two sidecar `cancel` mismatches. Both recorded requests targeted the chat ID from the same session insert. Mimic now binds the IDs at that insert and compares the cancellation against the resulting live target. Only the per-run trace and span IDs are normalized. The revised offline run (`run-c65ce166c0e9a18f`) passed all chat-window assertions in 12.5 seconds with the native companion absent, zero mismatches and zero upstream connections. Fresh-workspace replay and mapper parity remain open.

The fresh-workspace replay now matches the four recorded absent-ref checks for the generated name and branch. It preserves the repository, local and origin namespaces, and the relationship to the following workspace insert. The replay reached tab creation, draft switching and tab close (`run-e0f889a7c04c1f82`). The proxy still reported four mismatches with zero upstream connections. Its first mismatch was the random filename and delimiter of the temporary worktree script. The renderer then failed to reopen the tab through history.

A fresh recording with rules for the temporary script, log and delimiter replayed those shell requests. The first remaining mismatch was the watcher path. The renderer reads the checkout's `.git` pointer through Electron's local filesystem bridge. Without the checkout, it falls back to watching the checkout's missing `.git` path. Materializing a disposable linked worktree restored the repository Git directory but left its generated basename different from the recorded one (`run-03e6f08cce0647b0`). The history reopen assertion still failed.

## Pending reference cases

| Test area | Actions and states to inventory | Fixture |
| --- | --- | --- |
| Tabs and history | Create and switch by shortcut, reorder, rename, close and reopen populated chats, browse history, archive, fork and reset where offered | Three named chats including one populated chat and one untouched chat |
| Draft editing | Enter multiline text, recall prior prompts, select and quote, then check draft state after restarting the app | Prior turns and one unsent draft |
| Attachments and context | Add, paste, preview and remove files or images. Link issues or workspaces, use file paths, mentions and snippets, and observe rejected inputs. | Synthetic workspace, linked issue, image and file |
| Agent controls | Change agent or model, inspect provider-specific capabilities, toggle Fast and Plan, change permissions and loadouts, and test unavailable options | Every harness exposed by the pinned build and scripted agent processes |
| Composer voice | Start, stop and cancel speech input, including denied input if the pin supports it | Controlled audio input |
| Usage | Display context, remaining limits and populated usage after a turn | Scripted provider counters and a completed turn |
| Transcript | Search and navigate matches, copy the transcript, use user and assistant message menus, and inspect edit, retry, regenerate and share where offered | Several messages and repeated synthetic terms |
| Transcript resources | Open diffs, links and generated artifacts, including a missing target | Synthetic patch, link and artifact |
| Active turn and follow-ups | Stream, interrupt, queue or steer messages, edit or remove queued messages, resume, retry and recover after reconnect | Scripted slow, failed, blocked and completed turns plus two follow-ups |
| Approvals and attention | Respond to plan and tool approvals and agent questions. Observe unread, busy, waiting and blocked indications and where they navigate. | Two chats with independent state and one pending decision |
| Goals and todos | Submit through the goal toggle and command, inspect status, edit, resume and remove where available. Exercise todo lifecycle and persistence. | Scripted goal transitions and ordered todo updates |
| Checkpoints | Preview changes, restore a checkpoint between two turns and inspect transcript and Git state | Two scripted turns with distinct file changes |

Check menu entries and shortcuts against the installed build. The browser key adapter rejected Escape during discovery, so the current case dismisses menus through clicks. The first rename selector did not match the stock control. Both remain open.

[Keyboard shortcuts](https://www.conductor.build/docs/reference/keyboard-shortcuts) · [Agent controls](https://www.conductor.build/docs/reference/agent-behavior) · [Agent modes and goals](https://www.conductor.build/docs/concepts/agent-modes) · [Checkpoints](https://www.conductor.build/docs/reference/checkpoints) · [Slash commands](https://www.conductor.build/docs/reference/slash-commands) · [Todos](https://www.conductor.build/docs/reference/todos)
