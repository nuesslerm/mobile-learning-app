//! The `workspace`, `workspace.worktrees`, `files` and `files.edit` groups of the agent API (`libraries/agent-api/agent-api-workspace`). Each
//! method is answered by the executor that owns the workspace the params name (`rca-exec-channel`), relayed unchanged with its own error codes;
//! the service holds no workspace and touches no path. What the service keeps is which executor owns which workspace and where it lies (the
//! executor's root, a directory below it, a worktree under its base), and the progress of each worktree's setup.

mod application;
mod infrastructure;

pub use infrastructure::edit::{FilesEditGroup, EDIT_SERVED};
pub use infrastructure::files::{FilesGroup, FILES_SERVED};
pub use infrastructure::workspaces::{WorkspaceGroup, WORKSPACE_PENDING, WORKSPACE_SERVED};
pub use infrastructure::worktrees::{WorktreesGroup, WORKTREES_PENDING, WORKTREES_SERVED};

