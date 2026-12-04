"""Record and replay the pinned chat-window journey from a synthetic seed."""

import argparse
import contextlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import time
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Lock, Thread
from urllib.parse import urlsplit
from uuid import uuid4

import composer_attachments_fixture as composer_attachments
import composer_controls_fixture as composer_controls_proof
import claude_controls_fixture as claude_controls_proof
import codex_controls_fixture as codex_controls_proof
from claude_usage_fixture import verify_usage_capture, verify_usage_turns
import agent_retry_fixture
import plan_approval_fixture
from discovery_checkpoints import ConductorState, FixtureState, checkpoints
from discovery_coverage import merge_coverage, read_coverage, save_coverage, summarize_route
import fixture_http
from fixture_process import fixture_directory, renderer_input, run_fixture
import issue_picker_fixture as issue_picker
import linked_context_fixture as linked_context
import snippet_fixture
import todo_mention_fixture as todo_fixture
import voice_fixture
from loadout_share_fixture import LoadoutShare
from mcp_status_fixture import MODES as MCP_MODES, verify_status as verify_mcp_status
from model_fixture import (
    ACCOUNT, LOADOUT_MODES, ACCOUNT_ALIAS, approval_preferences, codex_loadout_favorites, configure_loadout_provider, configure_model_favorites,
    organization_response, prepare_model_replay, verify_approval_capture, verify_loadout_capture, verify_loadout_state, verify_loadout_turns,
)
from queue_fixture import (
    QUEUE_SETTINGS, STEERING_KEYS, STEERING_MODES, isolate_queue_scope, queue_delivery_replay, steering_prompt, verify_queue_delivery,
    verify_queue_autodelivery, verify_queue_failure_wire, verify_queue_scope, verify_steering_capture, verify_steering_provider,
)


HERE = Path(__file__).resolve().parent
WORKTREE_NAME = re.compile(r"[a-z][a-z0-9-]{1,63}")
INSERT = "INSERT INTO workspaces (local_id, id, project_id,"
RULES = {
    "schema": "mimic-rules/1",
    "rules": [
        {"kind": "uuid-ordinal"},
        {"kind": "timestamp", "keys": [], "placeholder": "<ts>"},
        {"kind": "volatile-string", "keys": {"spanId": "<trace>", "traceId": "<trace>"}},
        {"kind": "drop-header", "names": [
            "date", "host", "connection", "keep-alive", "content-length", "transfer-encoding",
            "user-agent", "accept-encoding", "sec-websocket-key", "sec-websocket-accept",
        ]},
        *[
            {"kind": "token", "pattern": pattern, "placeholder": placeholder}
            for pattern, placeholder in [
                (r"/fixture/tmp/conductor-script-[0-9]{13}-[a-z0-9]+[.]sh", "/fixture/tmp/conductor-script.sh"),
                (r"/fixture/tmp/conductor-[0-9]{13}-[a-z0-9]+[.]log", "/fixture/tmp/conductor-script.log"),
                (r"CONDUCTOR_EOF_[a-z0-9]+", "CONDUCTOR_EOF"),
            ]
        ],
    ],
}


def git(repository, *args):
    return subprocess.check_output(["git", "-C", repository, *args], text=True).strip()


def recorded_workspace_name(cassette):
    names = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        interaction = json.loads(line)
        for index in interaction["input"].get("workspaceInserts", []):
            request = interaction["steps"][index]["payload"]
            if not request["args"]["query"].startswith(INSERT):
                raise ValueError("The cassette did not record a workspace insert")
            names.append(request["args"]["values"][3])
    if len(names) != 1 or not WORKTREE_NAME.fullmatch(names[0]):
        raise ValueError("The chat window cassette must create one generated worktree")
    return names[0]


class FixtureRequests(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        return

    def send_fixture(self, status, body=None):
        self.send_response(status)
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Headers", "Accept, Conductor-Token, Content-Type, Authorization")
        self.send_header("Access-Control-Allow-Methods", "OPTIONS, GET, POST, PUT, DELETE")
        if body is not None:
            self.send_header("Content-Type", "application/json")
        self.end_headers()
        if body is not None:
            self.wfile.write(json.dumps(body).encode())

    def do_OPTIONS(self):
        self.send_fixture(204)

    def do_PUT(self):
        if self.server.snippets and self.server.snippets.handle(self, self.send_fixture):
            return
        self.send_fixture(404)

    def do_DELETE(self):
        if self.server.snippets and self.server.snippets.handle(self, self.send_fixture):
            return
        self.send_fixture(404)

    def do_GET(self):
        if self.server.snippets and self.server.snippets.handle(self, self.send_fixture):
            return
        if self.server.issue_provider and self.server.issue_provider.get(self, self.send_fixture):
            return
        if self.server.loadout_share and self.server.loadout_share.get(self, self.send_fixture):
            return
        token = self.headers.get("Conductor-Token", "")
        path = urlsplit(self.path).path
        if token.startswith("Bearer fx-"):
            if path == "/v1/me":
                account = ACCOUNT
                if self.server.issue_provider and self.server.issue_provider.mode == "linear":
                    account = {**ACCOUNT, "linear_oauth_token": issue_picker.LINEAR_TOKEN}
                self.send_fixture(200, account)
                return
            if self.server.model_favorites and (body := organization_response(path, ACCOUNT)):
                self.send_fixture(200, body)
                return
        self.send_fixture(404)

    def do_POST(self):
        if self.path == "/fixture/issue-branch" and self.server.restore_issue_branch:
            try:
                length = int(self.headers["Content-Length"])
                if not 0 < length < 4096:
                    raise ValueError("Invalid fixture branch request length")
                command = json.loads(self.rfile.read(length))
                match = re.fullmatch(r"""cd "([^"]+)" && git branch -m 'fixture-linear-418'""", command)
                with self.server.worktree_lock:
                    checkout, original = self.server.checkout
                    if not match or Path(match[1]).resolve() != checkout.resolve() or (
                        git(checkout, "branch", "--show-current") != original
                    ):
                        raise ValueError("Unexpected issue branch checkout")
                    git(checkout, "branch", "-m", issue_picker.LINEAR_BRANCH)
            except (OSError, KeyError, TypeError, ValueError, subprocess.CalledProcessError):
                self.send_fixture(409)
                return
            self.send_fixture(204)
            return
        if self.server.snippets and self.server.snippets.handle(self, self.send_fixture):
            return
        if self.server.issue_provider and self.server.issue_provider.post(self, self.send_fixture):
            return
        if self.server.loadout_share and self.server.loadout_share.post(self, self.send_fixture):
            return
        if self.path == "/fixture/attachment-copy" and self.server.attachment_replay:
            try:
                length = int(self.headers.get("Content-Length", "0"))
                if not 0 < length < 4096:
                    raise ValueError("Invalid fixture attachment request")
                paths = json.loads(self.rfile.read(length))
                with self.server.worktree_lock:
                    self.server.attachment_replay.copy(paths)
            except (TypeError, ValueError, OSError):
                self.send_fixture(400)
                return
            self.send_fixture(204)
            return
        if urlsplit(self.path).path != "/fixture/worktree" or self.server.recorded_name is None:
            self.send_fixture(404)
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 200:
                raise ValueError()
            name, branch = json.loads(self.rfile.read(length))
            if not WORKTREE_NAME.fullmatch(name) or not re.fullmatch(re.escape(name) + r"/[a-z0-9]{4,16}", branch):
                raise ValueError()
        except (TypeError, ValueError):
            self.send_fixture(400)
            return

        with self.server.worktree_lock:
            try:
                self.materialize_worktree(name, branch)
            except (OSError, ValueError, subprocess.CalledProcessError):
                self.send_fixture(409)
                return
        self.send_fixture(204)

    def materialize_worktree(self, name, branch):
        server = self.server
        destination = server.worktrees / name
        if server.checkout is None:
            staging = server.worktrees / server.recorded_name
            git(server.repository, "worktree", "add", "--quiet", "-b", branch, str(staging), server.commit)
            if staging != destination:
                git(server.repository, "worktree", "move", str(staging), str(destination))
            server.checkout = (destination, branch)
        if server.checkout != (destination, branch):
            raise ValueError("The fixture recorded a single workspace")
        git_dir = git(destination, "rev-parse", "--absolute-git-dir")
        if Path(git_dir).name != server.recorded_name:
            raise ValueError("The Git metadata directory must match the recorded basename")


def replay_prepare(url, workspace_prepare):
    return f"""(() => {{
      if (!({workspace_prepare})) return false;
      const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
      const invoke = bridge.invoke;
      const withWorktree = async function(command, args, options) {{
        const result = await invoke.call(this, command, args, options);
        if (command === "plugin:sql|execute" && args?.query?.startsWith({json.dumps(INSERT)})) {{
          const response = await fetch("{url}/fixture/worktree", {{
            method: "POST",
            credentials: "omit",
            body: JSON.stringify([args.values[3], args.values[6]]),
          }});
          if (response.status !== 204) throw new Error("The disposable Git worktree could not be materialized");
        }}
        return result;
      }};
      bridge.invoke = withWorktree;
      return bridge.invoke === withWorktree;
    }})()
    """


def seed_profile(fixture, repository, source, queue_resume, *, stream_turn=False, default_model=None):
    database = (fixture / "native/conductor.db").resolve(strict=True)
    if not database.is_relative_to(fixture.resolve()):
        raise ValueError("The trial database lies outside the disposable profile")
    agent = fixture / "native/fixture-agent"
    agent.mkdir()
    shutil.copy2(HERE / "queue-resume-agent/thread.json", agent)
    provider = "mapper-agent" if stream_turn else "queue-resume-agent"
    shutil.copy2(HERE / provider / "codex", agent)
    if stream_turn:
        (agent / "quota-unavailable").touch()
    settings = {
        "local_control_plane_enabled": "false",
        "codex_executable_path": str(agent / "codex"),
    }
    if stream_turn:
        settings["enterprise_data_privacy"] = "true"
    if default_model is not None:
        settings["default_model"] = default_model
    if queue_resume:
        settings.update(QUEUE_SETTINGS)
    with contextlib.closing(sqlite3.connect(database)) as db, db:
        if db.execute("SELECT name FROM repos").fetchall() != [("conductor-fixture",)]:
            raise ValueError("The seed profile must contain only the synthetic repository")
        for table in ("session_messages", "sessions", "identity_associations", "workspaces"):
            db.execute(f"DELETE FROM {table}")
        db.execute("UPDATE repos SET root_path=?, remote_url=?", (str(repository), str(source)))
        db.executemany(
            """INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at)
               VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))""",
            settings.items(),
        )


DISCOVERY_SEEDS = {"empty": (0, 0), "open-tabs": (2, 0), "closed-history": (1, 1)}


def prepare_discovery_state(state, database, repository, worktrees, commit):
    open_chats, closed_chats = DISCOVERY_SEEDS[state]
    if open_chats:
        ConductorState.restore(FixtureState(database, repository, worktrees, commit, git), {
            "openChats": str(open_chats), "closedChats": str(closed_chats), "activeIndex": "0",
        })
    else:
        with contextlib.closing(sqlite3.connect(database)) as db:
            if db.execute("SELECT COUNT(*) FROM workspaces").fetchone()[0] != 0:
                raise ValueError("Discovery requires a fresh workspace database")


def workspace_outcome(database, repository, worktrees, pinned_commit):
    with contextlib.closing(sqlite3.connect(database)) as db:
        workspaces = db.execute("SELECT id, intended_target_branch, active_session_id, directory_name FROM workspaces").fetchall()
        sessions = db.execute("SELECT id, workspace_id, is_hidden, closed_at FROM sessions").fetchall()
    chats = [(session, workspace) for session, workspace, hidden, closed in sessions if not hidden and closed is None]
    target = [w for w in workspaces if w[1] in ("fixture-target", "origin/fixture-target")]
    workspace = workspaces[0] if len(workspaces) == 1 else None
    active = workspace is not None and (workspace[2], workspace[0]) in chats
    branch = workspace[1] if workspace else None
    if branch and branch not in ("fixture-target", "origin/fixture-target", "main", "origin/main"):
        branch = "other"
    entries = git(repository, "worktree", "list", "--porcelain", "-z").rstrip("\0").split("\0\0")
    linked = [entry.split("\0") for entry in entries if entry.split("\0", 1)[0] != f"worktree {repository.resolve()}"]
    checkout_head = None
    if workspace and len(linked) == 1 and WORKTREE_NAME.fullmatch(workspace[3] or ""):
        path = (worktrees / workspace[3]).resolve()
        if path.parent == worktrees.resolve() and path.is_dir() and f"worktree {path}" in linked[0]:
            checkout_head = next((field[5:] for field in linked[0] if field.startswith("HEAD ")), None)
    checkout_matches = checkout_head is not None and checkout_head == pinned_commit
    return {"ok": len(target) == 1 and len(chats) == len(sessions) == 2 and active
            and checkout_matches and all(chat[1] == workspace[0] for chat in chats),
            "workspaces": len(workspaces), "targetWorkspaces": len(target), "intendedTargetBranch": branch,
            "openChats": len(chats), "closedChats": sum(closed is not None for _, _, _, closed in sessions),
            "activeChatOpen": active, "linkedWorktrees": len(linked), "checkoutHead": checkout_head,
            "checkoutMatchesSeed": checkout_matches}


def run(mode, args, cassette, attempt=None):
    issues = getattr(args, "issue_picker", None)
    snippets = getattr(args, "snippets", None)
    link_context = getattr(args, "linked_context", False)
    todo_mention = getattr(args, "todo_mention", False)
    voice = getattr(args, "voice", False)
    claude_usage = getattr(args, "claude_usage", False)
    claude_controls = getattr(args, "claude_controls", False)
    codex_controls = getattr(args, "codex_controls", False)
    approval_settings = getattr(args, "approval_settings", False)
    composer_controls = getattr(args, "composer_controls", False)
    draft_restart = getattr(args, "draft_restart", False)
    codex_loadout = getattr(args, "codex_loadout", None)
    model_favorites = claude_usage or claude_controls or codex_controls or approval_settings or composer_controls or bool(codex_loadout)
    file_tree = getattr(args, "file_tree", False)
    attachments = getattr(args, "composer_attachments", False)
    terminal_history = getattr(args, "terminal_history", False)
    terminal_attachment = getattr(args, "terminal_attachment", False)
    terminal_current = getattr(args, "current_terminal", False)
    send_and_reopen = getattr(args, "send_and_reopen", False)
    terra_default = getattr(args, "terra_default", False)
    queue_scope = getattr(args, "queue_scope", False)
    steering = getattr(args, "steering", None)
    queue_delivery = getattr(args, "queue_delivery", False)
    queue_failure = getattr(args, "queue_failure", False)
    stock_queue_scope = getattr(args, "stock_queue_scope", False)
    agent_retry = getattr(args, "agent_retry", None)
    plan_approval = getattr(args, "plan_approval", False)
    plan_feedback = getattr(args, "plan_feedback", False)
    plan_handoff_send = getattr(args, "plan_handoff_send", False)
    plan_handoff = getattr(args, "plan_handoff", False) or plan_handoff_send
    stock_claude_retry = getattr(args, "stock_claude_retry", False) or agent_retry == "claude"
    stock_claude_queue = getattr(args, "stock_claude_queue", False)
    stock_mcp = getattr(args, "stock_mcp", None)
    mcp = getattr(args, "mcp_status", None) or stock_mcp
    assistant_fork = getattr(args, "assistant_fork", False) or getattr(args, "stock_assistant_fork", False)
    queue_resume = args.queue_resume or queue_scope or stock_queue_scope
    composer = bool(attempt and attempt["flow"] == "composer-discovery")
    with fixture_directory(prefix="c3-chat-") as temporary, contextlib.ExitStack() as stack:
        trial = Path(temporary)
        fixture = trial / "fixture"
        repository = trial / "conductor-fixture"
        subprocess.run(["cp", "-cR", args.seed, fixture], check=True)
        subprocess.run(["git", "clone", "--shared", "--quiet", "-b", "fixture-target", args.repository, repository], check=True)
        pinned_commit = git(repository, "rev-parse", "refs/remotes/origin/fixture-target")
        worktrees = fixture / "renderer/conductor/workspaces/conductor-fixture"
        if not worktrees.resolve().is_relative_to(fixture.resolve()):
            raise ValueError("The checkout directory lies outside the disposable profile")
        if worktrees.exists():
            shutil.rmtree(worktrees)
        worktrees.mkdir(parents=True)

        def cleanup():
            for row in git(repository, "worktree", "list", "--porcelain").splitlines():
                if not row.startswith("worktree "):
                    continue
                path = Path(row.removeprefix("worktree ")).resolve()
                if path != repository.resolve():
                    if not path.is_relative_to(worktrees.resolve()):
                        raise ValueError("Trial worktree lies outside the disposable profile")
                    git(repository, "worktree", "remove", "--force", str(path))

        stack.callback(cleanup)
        stream_turn = attempt is None and not (queue_resume or steering or queue_delivery or queue_failure or terminal_history or agent_retry or stock_claude_retry or stock_claude_queue or mcp or assistant_fork or approval_settings or composer_controls or draft_restart or claude_controls or codex_controls)
        model = {"default_model": "gpt-5.6-terra"} if terra_default else {}
        seed_profile(fixture, repository, args.repository, queue_resume or steering or queue_delivery or queue_failure or composer or stock_claude_queue,
                     stream_turn=stream_turn or assistant_fork or approval_settings or composer_controls or claude_controls or codex_controls, **model)
        if terra_default:
            (fixture / "native/fixture-agent/verify-terra-default").touch()
        if plan_approval or plan_handoff or plan_feedback:
            (fixture / "native/fixture-agent/plan-approval").touch()
            (fixture / "native/fixture-agent/stock-plan-approval").touch()
        if plan_feedback:
            (fixture / "native/fixture-agent/plan-feedback").touch()
        if plan_handoff_send:
            (fixture / "native/fixture-agent/plan-handoff-send").touch()
            (fixture / "native/fixture-agent/stock-profile").touch()
        if file_tree:
            agent = fixture / "native/fixture-agent"
            (agent / "file-tree").touch()
            (agent / "stock-profile").touch()
        if terminal_attachment:
            agent = fixture / "native/fixture-agent"
            (agent / "terminal-attachment").touch()
            if terminal_current:
                (agent / "current-terminal-attachment").touch()
            (agent / "stock-profile").touch()
        attachment_config = None
        if attachments:
            agent = fixture / "native/fixture-agent"
            attachment_config = composer_attachments.configure(agent)
            (agent / "stock-profile").touch()
        if issues:
            agent = fixture / "native/fixture-agent"
            issue_picker.configure(issues, fixture / "native", fixture / "native/conductor.db", agent)
            (agent / "stock-profile").touch()
        if voice:
            voice_fixture.configure(fixture / "native/conductor.db", fixture / "native/fixture-agent")
        if todo_mention:
            agent = fixture / "native/fixture-agent"
            pinned_commit = todo_fixture.configure(repository, agent, fixture / "native/conductor.db")
            (agent / "stock-profile").touch()
        linked_config = None
        if link_context:
            agent = fixture / "native/fixture-agent"
            linked_config = linked_context.configure(fixture / "native/conductor.db", repository, worktrees, agent)
            (agent / "stock-profile").touch()
        if assistant_fork:
            agent = fixture / "native/fixture-agent"
            (agent / "closed-transcript").touch()
            (agent / "stock-profile").touch()
        state_context = FixtureState(fixture / "native/conductor.db", repository, worktrees, pinned_commit, git)
        seeded = draft_restart or composer_controls or claude_controls or codex_controls or queue_scope or steering or queue_delivery or queue_failure or agent_retry in ("codex", "new-chat")
        seeded_checkout = composer_controls_proof.seed_draft_workspace(state_context) if seeded else None
        if queue_scope or steering or queue_delivery or queue_failure or agent_retry:
            isolate_queue_scope(state_context.database, steering=steering)
        if agent_retry in ("codex", "new-chat"):
            (fixture / "native/fixture-agent/codex-retry").write_text(agent_retry)
        if steering:
            (fixture / "native/fixture-agent/steering-prompt").write_text(steering_prompt(steering))
        if queue_delivery:
            (fixture / "native/fixture-agent/queue-delivery").touch()
        if stock_claude_retry or stock_claude_queue:
            from claude_retry_fixture import configure

            prepare_discovery_state("open-tabs", state_context.database, repository, worktrees, pinned_commit)
            provider = "claude-queue-agent" if stock_claude_queue else "claude-retry-agent"
            configure(state_context.database, fixture / "native/fixture-agent", provider)
        if stock_mcp:
            prepare_discovery_state("open-tabs", state_context.database, repository, worktrees, pinned_commit)
        if mcp:
            (fixture / "native/fixture-agent/mcp-status-mode").write_text(mcp)
        if attempt and ("discovery" in attempt or composer):
            origin = attempt.get("checkpointOrigin", {})
            if "state" in origin:
                checkpoints.restore_state(ConductorState, state_context, origin["state"])
            else:
                seed_state = origin.get("seed", attempt["seed"]["state"])
                if not isinstance(seed_state, str) or seed_state not in DISCOVERY_SEEDS:
                    raise checkpoints.CheckpointError("Checkpoint uses an unknown Conductor seed")
                prepare_discovery_state(seed_state, state_context.database, repository, worktrees, pinned_commit)
        server = stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), FixtureRequests))
        server.attachment_replay = None
        if mode == "replay" and (attachment_config or issues in issue_picker.ISSUES):
            files = issue_picker.markdown_files(issues) if issues in issue_picker.ISSUES else None
            server.attachment_replay = composer_attachments.ReplayFiles(
                attachment_config, worktrees, fixture, cassette, generated_files=files,
            )
        server.model_favorites = model_favorites
        server.snippets = snippet_fixture.Snippets(snippets, offline=mode == "replay") if snippets else None
        server.issue_provider = issue_picker.IssueProvider(issues, offline=mode == "replay") if issues else None
        server.restore_issue_branch = mode == "replay" and issues == "linear"
        server.loadout_share = LoadoutShare() if codex_loadout == "share" else None
        server.recorded_name = (recorded_workspace_name(cassette)
                                if mode == "replay" and not seeded_checkout and not stock_claude_retry else None)
        server.worktree_lock = Lock()
        server.checkout = seeded_checkout
        server.repository, server.worktrees, server.commit = repository, worktrees, pinned_commit
        Thread(target=server.serve_forever, daemon=True).start()
        stack.callback(server.shutdown)

        address = f"127.0.0.1:{server.server_port}"
        account_origin = f"http://{address}"
        issue_origin = (
            stack.enter_context(fixture_http.proxy(mode, args.out, account_origin, "issue"))
            if issues in issue_picker.ISSUES else None
        )
        snippet_origin = None
        if snippets:
            if snippets != "disabled":
                snippet_origin = stack.enter_context(fixture_http.proxy(mode, args.out, account_origin, "snippet"))
            snippet_fixture.configure(snippets, fixture / "native", fixture / "native/conductor.db",
                                      fixture / "native/fixture-agent", account_origin)
        if model_favorites:
            agent = fixture / "native/fixture-agent"
            shutil.copy2(HERE / "mapper-agent/claude", agent)
            if approval_settings or composer_controls:
                (agent / "claude-signed-out").touch()
            favorites = codex_loadout_favorites(codex_loadout)
            if claude_usage:
                favorites[1] = ("claude", "sonnet-4-6")
            if claude_controls:
                favorites = claude_controls_proof.FAVORITES
                claude_controls_proof.configure(agent)
            if codex_controls:
                codex_controls_proof.configure(agent)
            configure_model_favorites(fixture / "native", fixture / "native/conductor.db", agent,
                                      account_origin, favorites)
            if codex_loadout:
                configure_loadout_provider(agent, codex_loadout)
        workspace_prepare = (HERE / "workspace-chat.js").read_text()
        if snippets == "team":
            workspace_prepare = f"((window.__wfShowAccountMenu = true) && ({workspace_prepare}))"
        if mode == "reference":
            bootstrap = (HERE / "chat-window-bootstrap.js").read_text()
            expression = f"({bootstrap}) && ({workspace_prepare})"
            cassette.mkdir(mode=0o700)
            rules = RULES
            if assistant_fork or agent_retry == "new-chat":
                from assistant_fork_fixture import TRANSCRIPT_PATH_RULES

                rules = {**rules, "rules": [*rules["rules"], *TRANSCRIPT_PATH_RULES]}
            if plan_handoff:
                rules = {**rules, "rules": [*rules["rules"], *plan_approval_fixture.HANDOFF_PATH_RULES]}
            if terminal_attachment:
                from terminal_attachment_fixture import TERMINAL_PATH_RULES

                rules = {**rules, "rules": [*rules["rules"], *TERMINAL_PATH_RULES]}
            if todo_mention:
                rules = {**rules, "rules": [*rules["rules"], todo_fixture.TODO_PATH_RULE]}
            if snippets or claude_controls or codex_controls:
                rules = {**rules, "rules": [*rules["rules"],
                                          {"kind": "volatile-string", "keys": {"launchPrefix": "<launch-time>"}}]}
            if file_tree:
                from file_tree_fixture import ATTACHMENT_PATH_RULE

                rules = {**rules, "rules": [*rules["rules"], ATTACHMENT_PATH_RULE]}
            if attachments:
                rules = {**rules, "rules": [*rules["rules"], *composer_attachments.ATTACHMENT_PATH_RULES]}
            if issues in issue_picker.ISSUES:
                rules = {**rules, "rules": [*rules["rules"], issue_picker.ATTACHMENT_PATH_RULE,
                                          issue_picker.WORKSPACE_PATH_RULE]}
            (cassette / "rules.json").write_text(json.dumps(rules, indent=2) + "\n")
            mode_options = ["--record-set", cassette]
        else:
            expression = replay_prepare(f"http://{address}", workspace_prepare)
            mode_options = [
                "--set", cassette, "--reply-path",
                f"/fixture/trial={trial},/fixture/conductor={fixture},/fixture/reference={args.repository.parent}",
            ]
            if claude_controls or codex_controls or queue_scope or steering or queue_delivery or queue_failure or agent_retry:
                mode_options[-1] += f",/fixture/conductor/renderer/={fixture.resolve() / 'renderer'}/"
            if terminal_attachment:
                mode_options[-1] += f",/fixture/conductor/native/={fixture.resolve() / 'native'}/"
            if queue_failure:
                mode_options.extend(["--settle-ms", "35"])
        if assistant_fork or send_and_reopen or terminal_attachment or model_favorites or file_tree or attachments or issues or link_context or todo_mention or voice or snippets or draft_restart:
            composer_ready = (HERE / "mapper-composer-ready.js").read_text()
            expression = f"({expression}) && ({composer_ready})"
        if snippets == "team" or seeded_checkout:
            session_reads = (HERE / "workspace-session-reads.js").read_text()
            expression = f"({expression}) && ({session_reads})"
        if seeded_checkout:
            identity_reads = composer_controls_proof.seeded_identity_reads(state_context.database)
            expression = f"({identity_reads}) && ({expression})"
        if server.loadout_share:
            share = (HERE / "loadout-share.js").read_text()
            expression = f"({expression}) && ({share})"
        if (model_favorites or snippets) and mode == "replay":
            mode_options[-1] += f",{ACCOUNT_ALIAS}={account_origin}"
        if terminal_attachment:
            terminal_ready = (HERE / "terminal-attachment-ready.js").read_text()
            expression = f"({expression}) && ({terminal_ready})"
        if attachment_config:
            restore_origin = account_origin if server.attachment_replay else None
            expression = composer_attachments.prepare(expression, attachment_config, restore_origin)
        if issue_origin:
            expression = issue_picker.prepare(
                expression, issue_origin, issues, repository if issues == "github" else None,
                restore_branch=account_origin + "/fixture/issue-branch" if server.restore_issue_branch else None,
            )
            if server.attachment_replay:
                expression = composer_attachments.prepare_restore(expression, account_origin)
        if linked_config:
            expression = linked_context.prepare(expression, linked_config)
        if snippet_origin:
            expression = snippet_fixture.redirect(expression, account_origin, snippet_origin)
        if voice:
            expression = voice_fixture.prepare(expression)
        if queue_failure:
            expression = f"({expression}) && ({(HERE / 'queue-failure.js').read_text()})"
        if plan_feedback:
            expression = f"({expression}) && ({(HERE / 'plan-feedback-clipboard.js').read_text()})"
        prepare = trial / "prepare.js"
        prepare.write_text(expression)
        script = HERE / ("queue-resume.lua" if args.queue_resume else "chat-window.lua")
        if queue_scope or stock_queue_scope:
            script = HERE / "queue-tab-scope.lua"
        if steering:
            script = HERE / "queue-steering.lua"
        if queue_delivery:
            script = HERE / "queue-delivery.lua"
        if queue_failure:
            script = HERE / "queue-failure.lua"
        if agent_retry in ("codex", "new-chat"):
            script = HERE / "codex-retry.lua"
        if stock_claude_retry:
            script = HERE / "claude-retry.lua"
        if stock_claude_queue:
            script = HERE / "claude-queue.lua"
        if terminal_history:
            script = HERE / "terminal-history.lua"
        if send_and_reopen:
            script = HERE / "send-and-reopen.lua"
        if terminal_attachment:
            script = HERE / "mapper-terminal-attachment-scripted.lua"
        if mcp:
            script = HERE / f"mcp-status-{mcp}.lua"
        if assistant_fork:
            script = HERE / "mapper-assistant-fork-scripted.lua"
        if claude_usage:
            script = HERE / "mapper-claude-usage-scripted.lua"
        if claude_controls:
            script = HERE / "mapper-claude-controls-scripted.lua"
        if codex_controls:
            script = HERE / "mapper-codex-controls-scripted.lua"
        if approval_settings:
            script = HERE / "mapper-approval-settings-scripted.lua"
        if plan_approval:
            script = HERE / "mapper-plan-approval-scripted.lua"
        if plan_handoff:
            script = HERE / "mapper-plan-handoff-scripted.lua"
        if plan_feedback:
            script = HERE / "mapper-plan-feedback-scripted.lua"
        if composer_controls:
            script = HERE / "mapper-composer-controls-scripted.lua"
        if draft_restart:
            script = HERE / "composer-draft-record.lua"
        if codex_loadout:
            script = HERE / "mapper-codex-loadout-scripted.lua"
        if file_tree:
            script = HERE / "mapper-file-tree-scripted.lua"
        if attachments:
            script = HERE / "mapper-composer-attachments-scripted.lua"
        if issues:
            script = HERE / "mapper-issue-picker-scripted.lua"
        if link_context:
            script = HERE / "mapper-linked-context-scripted.lua"
        if todo_mention:
            script = HERE / "mapper-todo-mention-scripted.lua"
        if voice:
            script = HERE / "mapper-voice-scripted.lua"
        if snippets:
            script = HERE / "mapper-snippets-scripted.lua"
        driver = []
        window = ["--offscreen"]
        environment = os.environ.copy()
        if plan_handoff_send:
            environment["WF_CONDUCTOR_FIXTURE_PLAN_HANDOFF_SEND"] = "1"
        if terra_default:
            environment["WF_CONDUCTOR_FIXTURE_CODEX_LABEL"] = "GPT-5.6 Terra"
        if terminal_attachment:
            environment.update(SHELL="/bin/zsh", WF_CONDUCTOR_FIXTURE_STOCK_TERMINAL="1")
            if terminal_current:
                environment["WF_CONDUCTOR_FIXTURE_CURRENT_TERMINAL"] = "1"
        if claude_usage:
            environment["WF_CONDUCTOR_FIXTURE_STOCK_CLAUDE_USAGE"] = "1"
        if codex_loadout:
            environment["WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT"] = codex_loadout
        if file_tree:
            environment["WF_CONDUCTOR_FIXTURE_FILE_TREE_WAIT_RENAME"] = "1"
        if attachments:
            environment["WF_CONDUCTOR_FIXTURE_ATTACHMENTS_WAIT_RENAME"] = "1"
        if issues:
            environment["WF_CONDUCTOR_FIXTURE_ISSUE_PICKER"] = issues
        if terminal_history or send_and_reopen or terminal_attachment or model_favorites or file_tree or attachments or issues or link_context or todo_mention or voice or snippets or draft_restart:
            shell = trial / "shell"
            shell.mkdir(mode=0o700)
            (shell / ".zshrc").write_text("PROMPT='fixture%# '\nunset HISTFILE\n")
            environment["ZDOTDIR"] = str(shell)
        if stream_turn:
            environment["WF_CONDUCTOR_FIXTURE_QUOTA"] = "unavailable"
        if snippets:
            environment["WF_CONDUCTOR_FIXTURE_SNIPPETS"] = snippets
            environment["WF_CONDUCTOR_FIXTURE_ONE_CHAT"] = "1"
        if mcp and not stock_mcp:
            environment["WF_CONDUCTOR_FIXTURE_MCP_CREATE"] = "1"
            environment["WF_CONDUCTOR_FIXTURE_ONE_CHAT"] = "1"
        if composer_controls or claude_controls or codex_controls or queue_scope or steering or queue_delivery or queue_failure or agent_retry in ("codex", "new-chat"):
            environment["WF_CONDUCTOR_FIXTURE_OPEN_CHAT"] = "1"
        if steering:
            environment["WF_CONDUCTOR_FIXTURE_STEERING"] = steering
        if agent_retry:
            environment["WF_CONDUCTOR_FIXTURE_AGENT_RETRY"] = agent_retry
        if queue_delivery:
            environment["WF_CONDUCTOR_FIXTURE_QUEUE_DELIVERY"] = str(fixture / "native/fixture-agent")
        if attempt:
            environment = {name: os.environ[name] for name in
                           ("PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "LC_ALL", "DEVELOPER_DIR",
                            "WF_USAGE", "WF_SITE", "WF_E2E_SHA") if name in os.environ}
            script = HERE / attempt["baseline"]
            window = []
        if attempt and attempt["driver"] == "agent":
            from agent_journey import planner

            script = args.out / "attempt.json"
            key = subprocess.check_output(["wf", "secret", "get", "MINIMAX_API_KEY"], text=True).strip()
            if not key:
                raise RuntimeError("The planner credential is unavailable")
            environment["WF_JOURNEY_PLANNER"] = stack.enter_context(planner(key, attempt))
            driver = ["--journey-driver", HERE / "agent_journey.py"]
        masks = f"{trial}=/fixture/trial,{args.repository.parent}=/fixture/reference"
        if model_favorites or snippets:
            masks += f",{account_origin}={ACCOUNT_ALIAS}"
        if snippets:
            masks += f",ws://{address}=/fixture/snippet-websocket"
        if todo_mention:
            masks += f",{todo_fixture.encoded_masks(fixture)}"
        command = [
            "wf", "mimic", "electron", "conductor", "run", mode, fixture, script,
            "--account-listener", address, *window, *driver, "--prepare-js", prepare, "--out", args.out / mode,
            "--mask", masks, *mode_options,
        ]
        if getattr(args, "transparent", False):
            command.append("--transparent")
        environment.pop("SSH_AUTH_SOCK", None)
        try:
            with (args.out / f"{mode}.json").open("w") as report, contextlib.ExitStack() as controller:
                inputs = None
                if file_tree:
                    inputs = controller.enter_context(renderer_input(
                        HERE / "mapper-file-tree.mjs", fixture, args.out / f"{mode}-file-tree-inputs.jsonl",
                    ))
                if attachments:
                    inputs = controller.enter_context(renderer_input(
                        HERE / "mapper-composer-attachments.mjs", fixture,
                        args.out / f"{mode}-attachment-inputs.jsonl", attachment_config,
                    ))
                if snippets and snippets != "disabled":
                    inputs = controller.enter_context(renderer_input(
                        HERE / "mapper-snippets.mjs", fixture, args.out / f"{mode}-snippet-inputs.jsonl", snippets,
                    ))
                if voice:
                    inputs = controller.enter_context(renderer_input(
                        HERE / "mapper-voice.mjs", fixture, args.out / f"{mode}-voice-inputs.jsonl",
                    ))
                if steering in STEERING_KEYS:
                    inputs = controller.enter_context(renderer_input(
                        HERE / "queue-keyboard.mjs", fixture, args.out / f"{mode}-keyboard-inputs.jsonl", steering,
                    ))
                if codex_controls:
                    inputs = controller.enter_context(renderer_input(
                        HERE / "mapper-codex-controls.mjs", fixture, args.out / f"{mode}-codex-inputs.jsonl",
                    ))
                if issues == "plain":
                    inputs = controller.enter_context(renderer_input(
                        HERE / "mapper-issue-picker.mjs", fixture,
                        args.out / f"{mode}-issue-url-inputs.jsonl", issue_picker.GITHUB_URL,
                    ))
                timeout = attempt.get("discovery", {}).get("seconds", 360) + 120 if attempt else 150
                result = run_fixture(command, stdout=report, timeout=timeout, env=environment)
                if (file_tree or attachments or issues or link_context or todo_mention or voice or snippets
                        or claude_controls or codex_controls or plan_handoff_send or plan_feedback) and result.returncode:
                    error = fixture / "native/fixture-agent/fixture-error.log"
                    if error.is_file():
                        print(error.read_text(), file=sys.stderr, end="")
                result.check_returncode()
                if inputs is not None and inputs.wait(timeout=5) != 0:
                    raise RuntimeError("The renderer input driver failed")
        finally:
            if attempt and not composer:
                outcome = workspace_outcome(fixture / "native/conductor.db", repository, worktrees, pinned_commit)
                if "discovery" in attempt:
                    outcome.pop("ok")
                (args.out / "outcome.json").write_text(json.dumps({**outcome, "attempt": attempt["attempt"],
                                                                  "flow": attempt["flow"]}) + "\n")
        if attempt and not composer and "discovery" not in attempt and not outcome["ok"]:
            raise RuntimeError("Expected one fixture-target workspace with two open chats")
        if composer:
            from composer_discovery import verify_inputs, verify_turn

            reference = args.out / "reference"
            report = json.loads((reference / "report.json").read_text())
            if not report["ok"] or not report["agentFinished"] or report["attempt"] != attempt["attempt"]:
                raise RuntimeError("The composer journey did not finish")
            outcome = verify_turn(fixture / "native/fixture-agent/turns.jsonl")
            outcome["inputs"] = verify_inputs(reference / "run.inputs.jsonl", report["composerInputs"])
            (args.out / "outcome.json").write_text(json.dumps(outcome) + "\n")
        if stream_turn and not (plan_handoff or plan_feedback):
            turns = fixture / "native/fixture-agent/turns.log"
            if mode == "reference" and not (codex_loadout or file_tree or attachments or issues or link_context or snippets) and turns.read_text().splitlines() != ["turn/start"]:
                raise RuntimeError("The reference stream must use exactly one provider turn")
            if mode == "replay" and turns.exists():
                raise RuntimeError("Offline stream replay invoked the fixture provider")
        if claude_usage:
            counts = verify_usage_turns(fixture / "native/fixture-agent", mode)
            (args.out / f"{mode}-proof.json").write_text(json.dumps(counts) + "\n")
        if claude_controls:
            proof = claude_controls_proof.verify_provider(fixture / "native/fixture-agent", offline=(mode == "replay"))
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if codex_controls:
            proof = codex_controls_proof.verify_provider(fixture / "native/fixture-agent", offline=(mode == "replay"))
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if approval_settings:
            agent = fixture / "native/fixture-agent"
            if (agent / "turns.log").exists() or (agent / "claude-user.log").exists():
                raise RuntimeError("The approval settings journey must leave the draft unsent")
            proof = {"providerTurns": 0}
            if mode == "reference":
                preferences = approval_preferences(fixture / "native/conductor.db")
                if preferences != {"codex_tool_approval_policy": "default", "tool_approvals_enabled": "true"}:
                    raise RuntimeError("The fixture database is missing the approval preferences")
                proof["preferences"] = preferences
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if composer_controls:
            database = fixture / "native/conductor.db" if mode == "reference" else None
            proof = composer_controls_proof.verify_idle(fixture / "native/fixture-agent", database)
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if draft_restart:
            composer_controls_proof.reopen_draft(mode, command, environment, args.out, cassette, state_context.database)
            proof = composer_controls_proof.verify_idle(fixture / "native/fixture-agent", state_context.database)
            (args.out / f"{mode}-proof.json").write_text(json.dumps({**proof, "draftOnWire": False}) + "\n")
        if codex_loadout:
            provider_turns = 0
            if mode == "reference":
                verify_loadout_state(fixture / "native/conductor.db", codex_loadout)
                provider_turns = verify_loadout_turns(fixture / "native/fixture-agent", codex_loadout)
            proof = {"providerTurns": provider_turns}
            if server.loadout_share:
                proof.update(server.loadout_share.verify())
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if attachments:
            proof = composer_attachments.verify(fixture / "native/fixture-agent", worktrees, mode)
            wire = composer_attachments.verify_capture(cassette)
            if mode == "reference":
                proof.update(wire)
            else:
                restored = len(server.attachment_replay.restored)
                if restored != wire["acknowledgedLocalCopies"]:
                    raise ValueError(f"Replay restored {restored} recorded attachment copies")
                proof["restoredLocalCopies"] = restored
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if issues:
            agent = fixture / "native/fixture-agent"
            turns = 0
            if mode == "reference":
                turns = issue_picker.verify_turns(agent, fixture / "native/conductor.db", worktrees, issues)
            elif (agent / "turns.log").exists():
                raise RuntimeError("The offline issue picker invoked the provider")
            proof = {"providerTurns": turns, "issueRequests": server.issue_provider.verify()}
            wire = issue_picker.verify_capture(cassette, issues)
            if mode == "reference":
                proof.update(wire)
            elif server.attachment_replay:
                restored = len(server.attachment_replay.restored)
                if restored != wire["recordedCopies"]:
                    raise ValueError(f"Replay restored {restored} recorded issue attachment copies")
                proof["restoredLocalCopies"] = restored
                if server.restore_issue_branch:
                    checkout, _ = server.checkout
                    branch = git(checkout, "branch", "--show-current")
                    if branch != issue_picker.LINEAR_BRANCH:
                        raise ValueError("The replayed issue branch did not reach the checkout")
                    proof["restoredBranch"] = branch
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if snippets:
            proof = snippet_fixture.verify_capture(cassette, snippets)
            proof.update(server.snippets.verify())
            proof.update(snippet_fixture.verify_turns(fixture / "native/fixture-agent",
                                                      snippets if mode == "reference" else "disabled"))
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if voice:
            proof = voice_fixture.verify_capture(cassette)
            proof.update(voice_fixture.verify_shortcut(args.out / f"{mode}-voice-inputs.jsonl"))
            if mode == "reference":
                proof.update(voice_fixture.verify_turn(fixture / "native/fixture-agent"))
            else:
                proof["providerTurns"] = 0
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if todo_mention:
            proof = todo_fixture.verify_capture(cassette)
            if mode == "reference":
                proof.update(todo_fixture.verify_turn(fixture / "native/fixture-agent", worktrees))
            else:
                proof["providerTurns"] = 0
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if link_context:
            proof = linked_context.verify_capture(cassette)
            agent = fixture / "native/fixture-agent"
            if mode == "reference":
                proof.update(linked_context.verify_turns(agent, fixture / "native/conductor.db", worktrees))
            else:
                if (agent / "linked-context.log").exists():
                    raise RuntimeError("The offline linked-context journey invoked the provider")
                proof["providerTurns"] = 0
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if file_tree:
            from file_tree_fixture import verify_capture, verify_deliveries

            proof = verify_deliveries(fixture / "native/fixture-agent", worktrees, repository, mode)
            if mode == "reference":
                proof.update(verify_capture(cassette))
            (args.out / f"{mode}-proof.json").write_text(json.dumps(proof) + "\n")
        if terminal_attachment:
            snapshot = fixture / "native/fixture-agent/terminal-snapshot.log"
            if mode == "reference" and snapshot.read_text() != "pwd\n":
                raise RuntimeError("The provider did not verify the selected pwd snapshot")
        if terminal_history and (fixture / "native/fixture-agent/turns.jsonl").exists():
            raise RuntimeError("The terminal history journey invoked the fixture provider")
        if queue_resume:
            if mode == "reference":
                verify_queue_delivery(fixture / "native/fixture-agent/turns.jsonl")
                if queue_scope:
                    verify_queue_scope(cassette)
            elif (fixture / "native/fixture-agent/turns.jsonl").exists():
                raise RuntimeError("The offline queue replay invoked the fixture provider")
        if queue_failure:
            turns = fixture / "native/fixture-agent/turns.jsonl"
            if mode == "reference":
                verify_queue_delivery(turns)
                verify_queue_failure_wire(cassette)
            elif turns.exists():
                raise RuntimeError("The offline failed-queue replay started the provider")
        if queue_delivery:
            verify_queue_autodelivery(fixture / "native/fixture-agent", cassette, offline=mode == "replay")
        if steering:
            verify_steering_provider(fixture / "native/fixture-agent", steering, offline=mode == "replay")
            if mode == "reference":
                verify_steering_capture(cassette, steering)
        if plan_approval or plan_handoff or plan_feedback:
            plan_approval_fixture.verify_provider(fixture / "native/fixture-agent", offline=mode == "replay", handoff=plan_handoff, sent=plan_handoff_send, feedback=plan_feedback)
        if plan_handoff and mode == "reference":
            plan_approval_fixture.verify_handoff_state(state_context.database, worktrees, sent=plan_handoff_send)
            plan_approval_fixture.verify_handoff_wire(cassette, sent=plan_handoff_send)
        if agent_retry:
            agent_retry_fixture.verify_provider(fixture / "native/fixture-agent", agent_retry, offline=mode == "replay")
            if mode == "reference":
                agent_retry_fixture.verify_wire(cassette, agent_retry)
        elif stock_claude_retry and mode == "reference":
            from claude_retry_fixture import verify_delivery

            outcome = verify_delivery(fixture / "native/fixture-agent")
            (args.out / "outcome.json").write_text(json.dumps(outcome) + "\n")
        if stock_claude_queue:
            from claude_queue_fixture import verify_delivery as verify_claude_queue

            outcome = verify_claude_queue(state_context.database, fixture / "native/fixture-agent")
            (args.out / "outcome.json").write_text(json.dumps(outcome) + "\n")
        if mcp:
            provider_log = fixture / "native/fixture-agent/turns.jsonl"
            outcome = verify_mcp_status(cassette, provider_log, mcp, offline=(mode == "replay"))
            receipt = "outcome.json" if mode == "reference" else "replay-outcome.json"
            (args.out / receipt).write_text(json.dumps(outcome) + "\n")
        if assistant_fork:
            from assistant_fork_fixture import verify_fork

            outcome = verify_fork(state_context.database, fixture / "native/fixture-agent", mode)
            receipt = "outcome.json" if mode == "reference" else "replay-outcome.json"
            (args.out / receipt).write_text(json.dumps(outcome) + "\n")
        if mode == "replay" and server.checkout is None:
            if agent_retry != "claude" or not workspace_outcome(
                state_context.database, repository, worktrees, pinned_commit,
            )["ok"]:
                raise RuntimeError("Replay has no linked worktree at the fixture commit")
        if mode == "reference" and attempt and "discovery" in attempt:
            try:
                if snapshot := checkpoints.save_state(ConductorState, state_context):
                    (args.out / "checkpoint-state.json").write_text(json.dumps(snapshot))
            except (OSError, sqlite3.Error, subprocess.SubprocessError, checkpoints.CheckpointError) as error:
                (args.out / "checkpoint-warning.json").write_text(json.dumps({"error": type(error).__name__}))
        return json.loads((args.out / f"{mode}.json").read_text())


def archive_recording(directory, destination, *, allow_empty=False):
    recorded = json.loads((directory / "reference.json").read_text())["recorded"]
    if not recorded["ok"] or recorded["interactions"] < (0 if allow_empty else 1):
        raise ValueError("No complete Mimic recording")
    cassette = directory / "cassette"
    files = list(cassette.iterdir())
    if ({file.name for file in files} != {"cassette.json", "interactions.jsonl", "mimic.toml", "rules.json"}
            or any(file.is_symlink() or not file.is_file() for file in files)):
        raise ValueError("Unexpected files in the desktop recording")
    subprocess.run(["wf", "mimic", "verify", cassette], check=True)
    reference = directory / "reference"
    if recorded.get("trace") == "recording.trace.jsonl":
        from recording_progress import reconcile

        capture = reconcile(reference / recorded["trace"], cassette / "interactions.jsonl")
        (reference / "capture-audit.json").write_text(json.dumps(capture, indent=2) + "\n")
        if not capture["ok"]:
            raise ValueError("Mimic live capture disagrees with the saved cassette")
    names = set()
    lines = (cassette / "interactions.jsonl").read_text().splitlines()
    if len(lines) != recorded["interactions"]:
        raise ValueError("Recorder receipt disagrees with cassette interaction count")
    for line in lines:
        for step in json.loads(line).get("steps", []):
            payload = step.get("payload")
            if isinstance(payload, dict) and payload.get("type") == "invoke" and isinstance(payload.get("cmd"), str):
                names.add(payload["cmd"])
    destination.parent.mkdir(parents=True)
    cassette.rename(destination)
    return recorded["interactions"], names


def compare_recordings(root):
    result = subprocess.run(["wf", "mimic", "diff", root / "lua/cassette", root / "agent/cassette"],
                            stdout=subprocess.PIPE, text=True)
    if result.returncode not in (0, 1):
        result.check_returncode()
    diff = json.loads(result.stdout)
    if diff.get("schema") != "mimic-diff/1":
        raise ValueError("Missing Mimic exchange comparison")
    return {"summary": diff["summary"],
            "changedInteractions": [{"id": row["id"], "severity": row["severity"]}
                                    for row in diff["results"] if row["severity"] != "clean"]}


def compare_workspace_attempts(args):
    root = args.out
    task = json.loads((HERE / "workspace-chat.task.json").read_text())
    seed = {"repository": "conductor-fixture", "branch": "fixture-target",
            "commit": git(args.repository, "rev-parse", "refs/heads/fixture-target"),
            "workspaces": 0, "openChats": 0}
    summary = {"flow": task["flow"], "attempts": {}}
    commands = {}
    for kind in ("lua", "agent"):
        args.out = root / kind
        args.out.mkdir(mode=0o700)
        cassette = args.out / "cassette"
        attempt = {**task, "driver": kind, "attempt": str(uuid4()), "seed": seed, "hostedRun": os.getenv("GITHUB_RUN_ID")}
        (args.out / "attempt.json").write_text(json.dumps(attempt, indent=2) + "\n")
        entry = {"attempt": attempt["attempt"], "manifest": f"{kind}/attempt.json", "ok": False}
        summary["attempts"][kind] = entry
        try:
            run("reference", args, cassette, attempt)
            for filename in ("run.mp4", "run.inputs.jsonl"):
                path = args.out / "reference" / filename
                if not path.is_file() or path.stat().st_size == 0:
                    raise RuntimeError(f"Missing desktop capture evidence: {filename}")
            if kind == "agent":
                reference = args.out / "reference"
                report = json.loads((reference / "report.json").read_text())
                inputs = verify_agent_inputs(report, reference / "run.inputs.jsonl", attempt)
                if not inputs or not report.get("agentFinished"):
                    raise ValueError("The paired agent did not finish its task")
            entry["ok"] = True
        except (KeyError, RuntimeError, ValueError, OSError, sqlite3.Error, subprocess.SubprocessError) as error:
            entry["error"] = type(error).__name__
            print(f"{kind} attempt failed: {error}", file=sys.stderr)
        relative = f"{kind}/cassette"
        try:
            interactions, names = archive_recording(args.out, root / "verified-cassettes" / relative)
            commands[kind] = names
            entry.update(interactions=interactions, commands=len(names),
                         cassette={"artifact": "workspace-chat-cassettes", "path": relative})
        except (KeyError, ValueError, OSError, subprocess.SubprocessError) as error:
            entry.update(ok=False, recordingError=type(error).__name__)
        if kind == "agent" and (args.out / "reference/report.json").is_file():
            entry["decisions"] = f"{kind}/reference/report.json"
        for label, path in (("outcome", "outcome.json"), ("video", "reference/run.mp4"),
                            ("trace", "reference/run.inputs.jsonl")):
            if (args.out / path).is_file():
                entry[label] = f"{kind}/{path}"
    if len(commands) == 2:
        summary["recordedCommands"] = sorted(commands["agent"] | commands["lua"])
        summary["additionalAgentCommands"] = sorted(commands["agent"] - commands["lua"])
        try:
            summary["exchangeComparison"] = compare_recordings(root / "verified-cassettes")
        except (KeyError, ValueError, OSError, subprocess.SubprocessError) as error:
            summary["comparisonError"] = type(error).__name__
    (root / "comparison.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary))
    if "comparisonError" in summary or not all(entry["ok"] for entry in summary["attempts"].values()):
        raise RuntimeError("Incomplete workspace-chat comparison")


def verify_agent_inputs(report, trace, attempt):
    if any(report.get(key) != attempt[key] for key in ("driver", "attempt", "flow")):
        raise ValueError("The agent report belongs to a different attempt")
    prefix = report.get("checkpointInputs", [])
    route = attempt.get("discovery", {}).get("checkpointRoute", [])
    if len(prefix) != len(route) or (route and report.get("checkpointScreen") != route[-1]["nextScreen"]):
        raise ValueError("The checkpoint inputs did not restore their recorded screen")
    inputs = [("tap", step["tap"]) if "tap" in step else ("press", step["press"]) for step in prefix]
    for action in report["actions"]:
        if "tap" in action or "press" in action:
            if not all(action.get(field) for field in ("screen", "target", "nextScreen")):
                raise ValueError("Missing agent input outcome")
            kind = "tap" if "tap" in action else "press"
            inputs.append((kind, action[kind]))
    events = [json.loads(line) for line in trace.read_text().splitlines()]
    observed = [(event["kind"], event.get("ref") if event["kind"] == "tap" else event.get("key"))
                for event in events]
    if not report.get("ok") or observed != inputs:
        raise ValueError("Agent input trace disagrees with the completed journey")
    return len(inputs) - len(prefix)


def discover(args):
    paired = args.discover
    root = args.out
    coverage = root / "coverage.json"
    screens = {}
    routes = {}
    captures = {}
    commands = set()
    source_runs = set()
    checkpoint_index = {}
    fixture_key = (
        os.getenv("DISCOVERY_FIXTURE_KEY") or
        checkpoints.stable_key(json.loads((args.seed / "fixture.json").read_text())["pin"])
    )
    for previous in sorted(args.prior.glob("*/coverage.json")):
        merge_coverage(screens, read_coverage(previous))
        source_runs.add(previous.parent.name)
        index = json.loads(previous.read_text())
        source_runs.update(index.get("sourceRuns", []))
        commands.update(index.get("commands", []))
        for _, entry in checkpoints.candidates(index.get("checkpoints", {}), fixture_key, set()):
            checkpoints.remember(checkpoint_index, fixture_key, entry["origin"], entry["route"], state=entry.get("state"))
        for route, variants in index.get("captures", {}).items():
            known = captures.setdefault(route, {})
            for digest, recording in variants.items():
                known.setdefault(digest, recording)
        for route, recording in index.get("routes", {}).items():
            routes.setdefault(route, recording)
    saved_baseline = args.prior / "baseline.json"
    if saved_baseline.exists():
        baseline = json.loads(saved_baseline.read_text())
        if baseline["fixtureKey"] != os.getenv("DISCOVERY_FIXTURE_KEY"):
            raise ValueError("The previous baseline used a different desktop fixture")
    else:
        comparison = json.loads((paired / "comparison.json").read_text())
        if not all(comparison["attempts"][driver]["ok"] for driver in ("lua", "agent")):
            raise ValueError("Discovery requires a verified workspace-chat pair")
        merge_coverage(screens, read_coverage(paired / "agent/reference/coverage.json"))
        baseline = {"fixtureKey": os.getenv("DISCOVERY_FIXTURE_KEY"), "run": os.getenv("GITHUB_RUN_ID"),
                    "flow": comparison["flow"], "recordedCommands": comparison.get("recordedCommands", []),
                    "attempts": {k: v["attempt"] for k, v in comparison["attempts"].items()}}
        agent = comparison["attempts"]["agent"]
        if "decisions" in agent:
            report = json.loads((paired / agent["decisions"]).read_text())
            recording = {"run": baseline["run"], "attempt": agent["attempt"], "artifact": "workspace-chat-attempts",
                         "video": agent["video"], "trace": agent["trace"], "decisions": agent["decisions"],
                         "cassette": agent["cassette"]}
            manifest = paired / "verified-cassettes" / agent["cassette"]["path"] / "cassette.json"
            recording["contentHash"] = json.loads(manifest.read_text())["content_hash"]
            baseline["routes"] = {}
            summarize_route(report["actions"], screens, baseline["routes"], recording)
    for route, recording in baseline.get("routes", {}).items():
        # Earlier paired indexes stored the trace but omitted the adjacent agent report.
        recording.setdefault("decisions", str(Path(recording["trace"]).with_name("report.json")))
        routes[route] = recording
        if digest := recording.get("contentHash"):
            captures.setdefault(route, {})[digest] = recording
    commands.update(baseline.get("recordedCommands", []))
    (root / "baseline.json").write_text(json.dumps(baseline, indent=2))
    save_coverage(coverage, screens, source_runs, routes=routes, commands=commands, captures=captures, checkpoints=checkpoint_index)
    task = json.loads((HERE / "workspace-chat.task.json").read_text())
    state = args.seed_state
    open_chats, closed_chats = DISCOVERY_SEEDS[state]
    task.update(driver="agent", hostedRun=os.getenv("GITHUB_RUN_ID"), seed={
        "repository": "conductor-fixture", "branch": "fixture-target",
        "commit": git(args.repository, "rev-parse", "refs/heads/fixture-target"), "state": state,
        "workspaces": int(state != "empty"), "openChats": open_chats, "closedChats": closed_chats})
    deadline = time.monotonic() + 1200
    session = {"flow": "workspace-navigation", "run": task["hostedRun"], "seed": task["seed"], "segments": []}
    tried_controls = set(baseline.get("recordedControls", []))
    failed_controls = {}
    completed_segments = 0
    empty_segments = 0
    exhausted_start = False
    used_checkpoints = set()
    current_checkpoint = None
    deferred = False
    while deadline - time.monotonic() >= 30:
        if exhausted_start or empty_segments >= 2 or deferred:
            selected = next(checkpoints.candidates(checkpoint_index, fixture_key, used_checkpoints), None)
            if selected is None:
                if deferred:
                    session["stop"] = "planner-stopped-at-seed"
                elif empty_segments == 2 and session["segments"][-1].get("pendingNavigation"):
                    session["stop"] = "loading-timeout"
                else:
                    session["stop"] = "no-new-coverage"
                break
            key, current_checkpoint = selected
            used_checkpoints.add(key)
            empty_segments, exhausted_start, deferred = 0, False, False
        identifier = str(uuid4())
        args.out = root / identifier
        args.out.mkdir(mode=0o700)
        attempt = {**task, "attempt": identifier, "flow": session["flow"],
                   "goal": "Explore previously unrecorded workspace, chat, history and composer navigation.",
                   "discovery": {"coverage": "../coverage.json", "seconds": int(deadline - time.monotonic()),
                                 "recordedControls": sorted(tried_controls),
                                 "failedControls": {state: sorted(names) for state, names in failed_controls.items()},
                                 "previousFlows": [baseline["flow"]]}}
        segment = {"attempt": identifier, "artifact": os.getenv("SEGMENT_ARTIFACT", "desktop-discovery-segments")}
        if current_checkpoint:
            attempt["checkpointOrigin"] = current_checkpoint["origin"]
            attempt["discovery"]["checkpointRoute"] = current_checkpoint["route"]
            segment["checkpoint"] = key
        (args.out / "attempt.json").write_text(json.dumps(attempt, indent=2))
        session["segments"].append(segment)
        try:
            run("reference", args, args.out / "cassette", attempt)
        except (RuntimeError, ValueError, OSError, sqlite3.Error, subprocess.SubprocessError) as error:
            segment["error"] = type(error).__name__
            if current_checkpoint:
                deferred = True
            if isinstance(error, OSError):
                segment["errorErrno"] = error.errno
                segment["errorOrigin"] = traceback.extract_tb(error.__traceback__)[-1].name
        report_dir = args.out / "reference"
        evidence = {key: str(path.relative_to(root)) for key, filename in
                    (("video", "run.mp4"), ("trace", "run.inputs.jsonl"), ("decisions", "report.json"))
                    if (path := report_dir / filename).is_file()}
        segment.update(evidence)
        try:
            cassette = Path("verified") / identifier / "cassette"
            count, captured_commands = archive_recording(args.out, root / cassette, allow_empty=True)
            manifest = json.loads((root / cassette / "cassette.json").read_text())
            segment.update(interactions=count, cassette=str(cassette), contentHash=manifest["content_hash"])
            report = json.loads((report_dir / "report.json").read_text())
            if failed_inputs := report.get("failedInputs"):
                segment["failedInputs"] = failed_inputs
                for failed in failed_inputs:
                    failed_controls.setdefault(failed["screen"], set()).add(failed["target"])
            if "error" in segment:
                continue
            observed = read_coverage(report_dir / "coverage.json")
            segment["stop"] = report.get("stop", report.get("error"))
            if not (report_dir / "run.mp4").stat().st_size:
                raise ValueError("Missing discovery video")
            trace = report_dir / "run.inputs.jsonl"
            inputs = verify_agent_inputs(report, trace, attempt)
            segment["verifiedInputs"] = inputs
            if not count and not inputs and report.get("stop") != "reset":
                raise ValueError("Empty discovery segment without a reset")
            recording = {"run": task["hostedRun"], "attempt": identifier, "artifact": segment["artifact"],
                         "cassette": segment["cassette"], **evidence}
            segment.update(summarize_route(report["actions"], screens, routes, recording))
            if pending := segment.get("pendingNavigation"):
                tried_controls.add(pending["target"])
            if route := segment.get("route"):
                variants = captures.setdefault(route, {})
                digest = segment["contentHash"]
                if digest in variants:
                    segment["previousCapture"] = variants[digest]
                else:
                    variants[digest] = recording
            segment["newCommands"] = sorted(captured_commands - commands)
            commands.update(captured_commands)
            merge_coverage(screens, observed)
            changed = segment["newTransitions"] or segment["newCommands"]
            if (warning := args.out / "checkpoint-warning.json").is_file():
                segment["checkpointWarning"] = json.loads(warning.read_text())["error"]
            if changed and segment["stop"] != "loading-timeout":
                if (saved := args.out / "checkpoint-state.json").is_file():
                    snapshot = json.loads(saved.read_text())
                    checkpoints.remember(checkpoint_index, fixture_key, {"state": snapshot}, state=snapshot)
                candidates = [action.get("checkpointStep", {}) for action in report["actions"] if "target" in action]
                if not any(a.get("stillLoading") for a in report["actions"]) and all(candidates) and (route := checkpoints.capture_route(candidates)):
                    origin = current_checkpoint["origin"] if current_checkpoint else {"seed": state}
                    prefix = current_checkpoint["route"] if current_checkpoint else []
                    checkpoints.remember(checkpoint_index, fixture_key, origin, [*prefix, *route])
            save_coverage(coverage, screens, source_runs, routes=routes, commands=commands, captures=captures, checkpoints=checkpoint_index)
            empty_segments = 0 if changed else empty_segments + 1
            exhausted_start = bool(report.get("exhaustedStartingScreen")) and not changed
            if report.get("deferredStartingScreen") and not inputs:
                segment["deferredStartingScreen"] = report["deferredStartingScreen"]
            if exhausted_start:
                segment["exhaustedStartingScreen"] = report["exhaustedStartingScreen"]
        except (KeyError, ValueError, OSError, subprocess.SubprocessError) as error:
            segment["recordingError"] = type(error).__name__
        finally:
            if (audit := report_dir / "capture-audit.json").is_file():
                segment["captureAudit"] = str(audit.relative_to(root))
            (root / "session.json").write_text(json.dumps(session, indent=2))
            if "error" in segment or "recordingError" in segment:
                print(json.dumps({"discoveryRetry": segment}), flush=True)
                time.sleep(min(5, max(0, deadline - time.monotonic() - 30)))
        if "recordingError" in segment:
            deferred = bool(current_checkpoint)
            continue
        completed_segments += 1
        if segment.get("deferredStartingScreen"):
            deferred = True
        if segment["stop"] == "time-budget":
            session["stop"] = segment["stop"]
            break
    else:
        session["stop"] = "time-budget"
    if not completed_segments:
        session["stop"] = "incomplete"
    (root / "session.json").write_text(json.dumps(session, indent=2))
    if not completed_segments:
        raise RuntimeError("Discovery budget ended without a verified segment")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--transparent", action="store_true", help="route the original app endpoint through the macOS PF lease")
    parser.add_argument("seed", type=Path, help="private pinned seed with a synthetic account")
    parser.add_argument("repository", type=Path, help="synthetic Git repository with a fixture-target branch")
    parser.add_argument("out", type=Path, help="new directory for the reference, replay and cassette")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--claude-usage", action="store_true", help="compare Sonnet tab switches and context usage on stock and replay")
    modes.add_argument("--claude-controls", action="store_true", help="compare Sonnet Plan and Opus Fast on stock and replay")
    modes.add_argument("--codex-controls", action="store_true", help="compare Codex settings shortcuts on stock and replay")
    modes.add_argument("--approval-settings", action="store_true", help="compare provider settings and saved approval choices")
    modes.add_argument("--composer-controls", action="store_true", help="compare composer menus and the unsent draft")
    modes.add_argument("--draft-restart", action="store_true", help="compare multiline draft persistence after stock and replay restarts")
    modes.add_argument("--codex-loadout", choices=LOADOUT_MODES, help="compare a Codex Terra favorite on stock and replay")
    modes.add_argument("--agent", action="store_true", help="record a headed workspace-chat attempt with OpenCode")
    modes.add_argument("--snippets", choices=snippet_fixture.MODES)
    modes.add_argument("--voice", action="store_true", help="compare speech denial, cancellation and send")
    modes.add_argument("--todo-mention", action="store_true", help="verify the Todos mention reads the checkout file")
    modes.add_argument("--linked-context", action="store_true")
    modes.add_argument("--issue-picker", choices=issue_picker.MODES, help="compare GitHub or Linear issue attachments")
    modes.add_argument("--composer-attachments", action="store_true", help="compare external files and clipboard attachments")
    modes.add_argument("--file-tree", action="store_true", help="compare two file-tree mention actions and a copied attachment")
    modes.add_argument("--terminal-history", action="store_true", help="capture terminal output retained across panel hide and reopen")
    modes.add_argument("--terminal-attachment", action="store_true", help="record and replay attaching a command from a different terminal")
    modes.add_argument("--send-and-reopen", action="store_true", help="record and replay two streamed reply segments and reopen the same transcript")
    modes.add_argument("--steering", choices=STEERING_MODES, help="compare one steer of an active Codex turn")
    modes.add_argument("--queue-failure", action="store_true", help="compare copy, discard and retry on seeded failed rows")
    modes.add_argument("--queue-delivery", action="store_true", help="compare reordered automatic queue delivery")
    modes.add_argument("--queue-resume", action="store_true", help="record the native queued follow-up scenario")
    modes.add_argument("--queue-scope", action="store_true", help="compare two-tab queue isolation on stock and replay")
    modes.add_argument("--stock-queue-scope", action="store_true", help="record native queue isolation across two chat tabs")
    modes.add_argument("--stock-claude-retry", action="store_true", help="record retry of a failed stock Claude turn")
    modes.add_argument("--plan-handoff-send", action="store_true", help="compare explicit delivery of the handed-off plan")
    modes.add_argument("--plan-handoff", action="store_true", help="compare an unsent Codex plan handoff")
    modes.add_argument("--plan-feedback", action="store_true", help="compare copying a Codex plan and sending feedback")
    modes.add_argument("--plan-approval", action="store_true", help="compare stock and offline Codex plan approval")
    modes.add_argument("--agent-retry", choices=agent_retry_fixture.MODES, help="compare terminal errors and Retry")
    modes.add_argument("--stock-claude-queue", action="store_true", help="record Stop and Resume on a stock Claude queue")
    modes.add_argument("--stock-mcp", choices=("configured", "error"), help="record stock Codex MCP status and Refresh")
    modes.add_argument("--mcp-status", choices=MCP_MODES, help="compare Codex MCP status and Refresh on stock and replay")
    modes.add_argument("--assistant-fork", action="store_true", help="record and replay an assistant reply fork into a new tab")
    modes.add_argument("--stock-assistant-fork", action="store_true", help="record a stock assistant reply fork into a new tab")
    modes.add_argument("--composer-discovery", action="store_true", help="explore typing, slash commands, send and stop")
    modes.add_argument("--discover", type=Path, help="continue discovery from a verified paired attempt directory")
    parser.add_argument("--seed-state", choices=DISCOVERY_SEEDS, default="empty", help="starting desktop state for discovery")
    parser.add_argument("--prior", type=Path, help="directory of previously published coverage indexes")
    parser.add_argument("--current-terminal", action="store_true", help="attach the active terminal screen with --terminal-attachment")
    parser.add_argument("--terra-default", action="store_true", help="use Terra as the default model in --send-and-reopen")
    args = parser.parse_args()
    if args.terra_default and not args.send_and_reopen:
        parser.error("--terra-default requires --send-and-reopen")
    if args.current_terminal and not args.terminal_attachment:
        parser.error("--current-terminal requires --terminal-attachment")
    if args.seed_state != "empty" and not args.discover:
        parser.error("--seed-state requires --discover")
    if args.discover and not args.prior:
        parser.error("--discover requires --prior")
    args.seed = args.seed.resolve(strict=True)
    args.repository = args.repository.resolve(strict=True)
    secrets = json.loads((args.seed / "native/secrets.json").read_text())
    if not secrets.get("conductor_api_token", "").startswith("fx-"):
        raise ValueError("The seed profile must use the synthetic fixture account")
    args.out.mkdir(mode=0o700)
    args.out = args.out.resolve()
    if args.discover:
        discover(args)
        return
    if args.agent:
        compare_workspace_attempts(args)
        return
    if args.composer_discovery:
        attempt = {
            "attempt": str(uuid4()), "driver": "agent", "flow": "composer-discovery",
            "baseline": "queue-resume.lua", "seed": {"state": "closed-history"},
            "goal": "Explore multiline editing and the slash picker, then send and stop one held fixture prompt.",
        }
        (args.out / "attempt.json").write_text(json.dumps(attempt, indent=2) + "\n")
        cassette = args.out / "cassette"
        run("reference", args, cassette, attempt)
        archive_recording(args.out, args.out / "verified-cassette" / "cassette")
        return
    cassette = args.out / "cassette"
    run("reference", args, cassette)
    subprocess.run(["wf", "mimic", "verify", cassette, "--files"], check=True)
    if args.issue_picker in issue_picker.ISSUES:
        fixture_http.verify("reference", args.out, "issue")
    if args.terminal_history or args.stock_queue_scope or args.stock_claude_retry or args.stock_claude_queue or args.stock_mcp or args.stock_assistant_fork:
        return
    if args.plan_approval:
        derived = args.out / "plan-approval-replay-cassette"
        plan_approval_fixture.prepare_replay(cassette, derived)
        subprocess.run(["wf", "mimic", "verify", derived, "--files"], check=True)
        cassette = derived
    if args.plan_handoff_send or args.plan_feedback:
        name = "plan-feedback" if args.plan_feedback else "plan-handoff-send"
        derived = args.out / f"{name}-replay-cassette"
        plan_approval_fixture.prepare_followup_replay(cassette, derived, feedback=args.plan_feedback)
        subprocess.run(["wf", "mimic", "verify", derived, "--files"], check=True)
        cassette = derived
    if args.queue_delivery:
        derived = args.out / "queue-delivery-replay-cassette"
        queue_delivery_replay(cassette, derived)
        subprocess.run(["wf", "mimic", "verify", derived, "--files"], check=True)
        cassette = derived
    if args.terminal_attachment:
        from terminal_attachment_fixture import annotate_terminal_capture

        replay_cassette = args.out / "terminal-replay-cassette"
        annotate_terminal_capture(cassette, replay_cassette, terminals=1 if args.current_terminal else 2)
        subprocess.run(["wf", "mimic", "verify", replay_cassette, "--files"], check=True)
        cassette = replay_cassette
    if args.claude_usage or args.claude_controls or args.codex_controls or args.approval_settings or args.codex_loadout or args.composer_controls:
        derived = args.out / "model-replay-cassette"
        if args.codex_loadout:
            def verify(rows):
                verify_loadout_capture(rows, args.codex_loadout)
        elif args.claude_controls:
            verify = claude_controls_proof.verify_capture
        elif args.codex_controls:
            verify = codex_controls_proof.verify_capture
        elif args.composer_controls:
            verify = composer_controls_proof.verify_capture
        else:
            verify = verify_usage_capture if args.claude_usage else verify_approval_capture
        prepare_model_replay(cassette, derived, secrets["conductor_api_token"], verify)
        subprocess.run(["wf", "mimic", "verify", derived, "--files"], check=True)
        cassette = derived
    if args.issue_picker == "linear":
        derived = args.out / "issue-replay-cassette"
        issue_picker.prepare_replay(cassette, derived, secrets["conductor_api_token"])
        subprocess.run(["wf", "mimic", "verify", derived, "--files"], check=True)
        cassette = derived
    if args.snippets:
        if args.snippets != "disabled":
            fixture_http.verify("reference", args.out, "snippet")
        derived = args.out / "snippet-replay-cassette"
        snippet_fixture.prepare_replay(cassette, derived, secrets["conductor_api_token"], args.snippets)
        subprocess.run(["wf", "mimic", "verify", derived, "--files"], check=True)
        cassette = derived
    replay = run("replay", args, cassette)
    if not replay["ok"] or replay["nativePort"] is not None or replay["replay"] != {"mismatchCount": 0, "upstreamConnections": 0}:
        raise RuntimeError("The chat window replay did not qualify")
    result = {"ok": True, "replay": replay["replay"]}
    if args.issue_picker in issue_picker.ISSUES:
        result["issueHttp"] = fixture_http.verify("replay", args.out, "issue")
    if args.snippets and args.snippets != "disabled":
        replay_http = fixture_http.verify("replay", args.out, "snippet")
        reference_http = json.loads((args.out / "reference-snippet-http-proof.json").read_text())
        if replay_http["http"]["matched"] != reference_http["http"] or replay_http["http"]["reused"]:
            raise ValueError("Offline replay did not consume each recorded snippet exchange exactly once")
        result["snippetHttp"] = replay_http
    if args.queue_resume or args.queue_scope:
        result["queueResume"] = {"interrupts": 1, "queuedTurns": 1, "sameThread": True}
    print(json.dumps(result))


if __name__ == "__main__":
    main()
