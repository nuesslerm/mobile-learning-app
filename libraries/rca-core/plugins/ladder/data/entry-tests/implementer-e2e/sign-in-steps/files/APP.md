# The app

- **Welcome** is the first screen of a fresh install: `welcome-title`, and `welcome-start`, which opens **Sign in**.
- **Sign in**: the fields `sign-in-email` and `sign-in-password`, and `sign-in-submit`, which stays disabled until both fields have text. Tapping it shows `sign-in-busy` and nothing else while the server answers, for a second or two. Then **Terms** comes up, for someone who has not accepted them yet.
- **Terms**: a sheet with `terms-text`, a switch `terms-agree` that is off, and `terms-continue`, which is disabled until the switch is on. It opens **Conversations** at once.
- **Conversations**: `conversations-list` with the rows `conversation-row-0`, `conversation-row-1`, and so on, newest first. Until they are loaded there is only `conversations-skeleton`.
- **Conversation**: `conversation-title` is there at once with the text `…`; it is replaced when the messages arrive, together with the first appearance of `conversation-messages`.
