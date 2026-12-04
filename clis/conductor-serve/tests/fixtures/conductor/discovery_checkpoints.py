"""Conductor adapter for portable discovery checkpoints from disposable fixtures."""

from contextlib import closing
from dataclasses import dataclass
from pathlib import Path
import sqlite3
import sys
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parent.parents[3] / "mimic/cli/src/electron"))
import checkpoints
from discovery_coverage import screen


def checkpoint_screen(snapshot):
    announcement = ('- heading "Conductor is back"', '- button "More details →"')
    lines = (line for line in snapshot.splitlines() if not line.lstrip().startswith(announcement))
    return screen("\n".join(lines))


@dataclass(frozen=True)
class FixtureState:
    database: Path
    repository: Path
    worktrees: Path
    commit: str
    git: object


class ConductorState:
    name = "conductor-workspace/1"

    @staticmethod
    def save(fixture):
        with closing(sqlite3.connect(fixture.database.as_uri() + "?mode=ro", uri=True)) as db:
            if db.execute("SELECT name FROM repos").fetchall() != [("conductor-fixture",)]:
                return None
            if db.execute("SELECT EXISTS(SELECT 1 FROM session_messages)").fetchone()[0]:
                return None
            workspaces = db.execute("""
                SELECT local_id, active_session_id, workspace_path
                FROM workspaces WHERE state='ready' AND COALESCE(hosting_server_url, '')=''
            """).fetchall()
            if len(workspaces) != 1 or db.execute("SELECT COUNT(*) FROM workspaces").fetchone()[0] != 1:
                return None
            workspace, active, path = workspaces[0]
            if path is None:
                return None
            checkout = Path(path).resolve()
            if checkout.parent != fixture.worktrees.resolve() or not checkout.is_dir():
                return None
            if (fixture.git(checkout, "rev-parse", "HEAD") != fixture.commit
                    or fixture.git(checkout, "status", "--porcelain", "--untracked-files=no")):
                return None
            rows = db.execute("""
                SELECT id, status, COALESCE(is_hidden, 0), closed_at
                FROM sessions WHERE workspace_id=? ORDER BY created_at, id
            """, (workspace,)).fetchall()
            if not 1 <= len(rows) <= 8 or any(status != "idle" or bool(hidden) != bool(closed)
                                                 for _, status, hidden, closed in rows):
                return None
            open_chats = [chat for chat, _, hidden, _ in rows if not hidden]
            if active not in open_chats:
                return None
            return {"openChats": str(len(open_chats)), "closedChats": str(len(rows) - len(open_chats)),
                    "activeIndex": str(open_chats.index(active))}

    @staticmethod
    def restore(fixture, params, *, make_id=uuid4):
        if set(params) != {"openChats", "closedChats", "activeIndex"}:
            raise checkpoints.CheckpointError("Unexpected Conductor checkpoint parameters")
        try:
            open_chats, closed_chats, active = (int(params[key]) for key in ("openChats", "closedChats", "activeIndex"))
        except ValueError as error:
            raise checkpoints.CheckpointError("Invalid Conductor chat count") from error
        if not (1 <= open_chats <= 8 and 0 <= closed_chats <= 8 - open_chats and 0 <= active < open_chats):
            raise checkpoints.CheckpointError("Conductor checkpoint exceeds fixture bounds")

        with closing(sqlite3.connect(fixture.database)) as db, db:
            if db.execute("SELECT COUNT(*) FROM workspaces").fetchone()[0]:
                raise checkpoints.CheckpointError("Conductor checkpoint requires an unused fixture")
            projects = db.execute("SELECT id, name FROM repos").fetchall()
            if len(projects) != 1 or projects[0][1] != "conductor-fixture":
                raise checkpoints.CheckpointError("Checkpoint restore requires the disposable repository")
            workspace = str(make_id())
            directory = "fixture-workspace"
            checkout = fixture.worktrees / directory
            branch = "fixture-workspace/seed"
            fixture.git(fixture.repository, "worktree", "add", "--quiet", "-b", branch, str(checkout), fixture.commit)
            if fixture.git(checkout, "rev-parse", "HEAD") != fixture.commit:
                raise checkpoints.CheckpointError("Checkpoint worktree does not match the pinned commit")
            db.execute("""
                INSERT INTO workspaces
                    (local_id, id, project_id, directory_name, branch, placeholder_branch_name,
                     state, derived_status, initialization_parent_branch, intended_target_branch,
                     workspace_path, permission_level, remote_file_sync_enabled, is_computer_admin,
                     last_activity_at, created_at, updated_at)
                VALUES (?, ?, ?, ?, ?, ?, 'ready', 'in-progress', 'fixture-target', 'fixture-target',
                        ?, 'write', 0, 0, datetime('now'), datetime('now'), datetime('now'))
            """, (workspace, workspace, projects[0][0], directory, branch, branch, str(checkout)))
            chats = [str(make_id()) for _ in range(open_chats + closed_chats)]
            db.executemany("""
                INSERT INTO sessions
                    (id, workspace_id, status, agent_type, model, permission_mode, codex_thinking_level,
                     agent_personality, fast_mode, claude_effort_level, feed_offset, created_at, updated_at,
                     is_hidden, closed_at)
                VALUES (?, ?, 'idle', 'codex', 'gpt-5.6-sol', 'default', 'high',
                        'pragmatic', 0, 'high', -1, datetime('now', ?), datetime('now'), ?,
                        CASE WHEN ? THEN datetime('now') END)
            """, [(chat, workspace, f"{i - len(chats)} seconds", i >= open_chats, i >= open_chats)
                  for i, chat in enumerate(chats)])
            db.execute("UPDATE workspaces SET active_session_id=? WHERE local_id=?", (chats[active], workspace))
