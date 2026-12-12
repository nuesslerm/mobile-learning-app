---
status: open
area: conductor-serve
paths:
  - "docs/plans/conductor-desktop-rca/chat-window-inventory.md"
opened: 2026-12-04
last_verified: 2026-12-04
---
# Twenty-five extended desktop actions lack a complete parity comparison

The desktop matrix credits 79 core actions and 158 of 183 total actions. The following stock actions have reference recordings. Each group needs the named offline or RCA evidence before its rows earn credit. [Desktop action matrix](../plans/conductor-desktop-rca/chat-window-inventory.md#local-and-hosted-parity-evidence)

| Actions | Missing comparison |
| --- | --- |
| `composer-goal-panel`, `composer-goal-edit`, `composer-goal-pause`, `composer-goal-resume`, `composer-goal-clear` | Offline replay of each seeded panel control, including cancellation, exact edited objective, resumed state and removal across restart. The core goal journey separately covers the active-to-paused projection. |
| `agent-question-custom-and-navigation`, `agent-question-keyboard`, `agent-question-masked-input`, `agent-question-nonblocking-hint-availability`, `agent-question-cancel` | Offline and RCA runs for these exact multi-question, keyboard, masked input, hint and cancellation variants. The core answer journey uses one predefined choice. |
| `workspace-attention-plan-approve`, `workspace-attention-command-approval`, `workspace-attention-blocking-question` | Offline and RCA runs that follow the Home attention indicator to the pending tab and preserve the foreground tab state. |
| `composer-plan-suggestion-delivery` | Offline and RCA coverage of Add plans in an existing chat, with readback of the original plan file while the source card remains pending. |
| `agent-claude-write-denial-after-relaunch`, `agent-claude-write-approve-once`, `agent-claude-write-approve-session`, `agent-claude-write-approval-chat-scope` | A verified offline comparison of the write decision paths, including settings persistence, shortcuts and cross-chat boundaries. The inventory includes separate RCA receipts for selected write controls. |
| `agent-command-extended-choice-availability`, `agent-approval-tab-switch`, `agent-approval-socket-reconnect` | Offline and RCA journeys for the exact extended approval choices, tab-scoped visibility and an approval answered after replacement of the same chat's socket. |
| `agent-cancel-active`, `agent-cancel-shortcut`, `agent-failed-turn-recovery`, `agent-restart-command` | Offline and RCA comparisons for each interruption, recovery or restart entry point with the original thread and expected sequence of turns. |
