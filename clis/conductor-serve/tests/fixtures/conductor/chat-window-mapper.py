"""Run the pinned desktop fixture against a disposable RCA service and executor."""

import argparse
import contextlib
import hashlib
import json
import os
import re
import secrets
import select
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
from urllib.parse import urlsplit

import composer_attachments_fixture as composer_attachments
import composer_controls_fixture as composer_controls_proof
import agent_retry_fixture
import plan_approval_fixture
import claude_controls_fixture as claude_controls_proof
import codex_controls_fixture as codex_controls_proof
import fixture_http
from fixture_process import renderer_input, run_fixture
import issue_picker_fixture as issue_picker
import linked_context_fixture as linked_context
import snippet_fixture
import sonnet_reconnect_fixture
import todo_mention_fixture as todo_fixture
import voice_fixture
from loadout_share_fixture import LoadoutShare
from mcp_status_fixture import MODES as MCP_MODES, verify_cassette as verify_mcp_cassette, verify_provider as verify_mcp_provider
from model_fixture import (
    ACCOUNT, LOADOUT_MODES, approval_preferences, codex_loadout_favorites, configure_loadout_provider, configure_model_favorites,
    organization_response, verify_loadout_state, verify_loadout_turns,
)
from queue_fixture import (
    QUEUE_SETTINGS, STEERING_KEYS, STEERING_MODES, isolate_queue_scope, steering_prompt, verify_queue_delivery,
    verify_queue_autodelivery, verify_queue_failure_wire, verify_queue_scope, verify_steering_capture, verify_steering_provider,
)

HERE = Path(__file__).resolve().parent
NATIVE_SHA256 = "cc7a9398cae89e819fda7485276b8e0c3382d2285460169790721d64558e56f7"


class Account(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def reply(self, status, body=None):
        self.send_response(status)
        self.send_header('Access-Control-Allow-Origin','*')
        self.send_header('Access-Control-Allow-Headers','Accept, Conductor-Token, Content-Type, Authorization')
        self.send_header('Access-Control-Allow-Methods','OPTIONS, GET, POST, PUT, DELETE')
        if body is not None:
            self.send_header('Content-Type','application/json')
        self.end_headers()
        if body is not None:
            self.wfile.write(json.dumps(body).encode())

    def do_OPTIONS(self):
        self.reply(204)

    def do_PUT(self):
        if not (self.server.snippets and self.server.snippets.handle(self, self.reply)):
            self.reply(404)

    do_DELETE = do_PUT

    def do_POST(self):
        if self.server.snippets and self.server.snippets.handle(self, self.reply):
            return
        if self.server.issue_provider and self.server.issue_provider.post(self, self.reply):
            return
        if not (self.server.loadout_share and self.server.loadout_share.post(self, self.reply)):
            self.reply(404)

    def do_GET(self):
        if self.server.snippets and self.server.snippets.handle(self, self.reply):
            return
        if self.server.issue_provider and self.server.issue_provider.get(self, self.reply):
            return
        if self.server.loadout_share and self.server.loadout_share.get(self, self.reply):
            return
        path=urlsplit(self.path).path
        known=path=='/v1/me'
        fixture=self.headers.get('Conductor-Token','').startswith('Bearer fx-')
        if known and fixture:
            account = ACCOUNT
            if self.server.issue_provider and self.server.issue_provider.mode == "linear":
                account = {**ACCOUNT, "linear_oauth_token": issue_picker.LINEAR_TOKEN}
            self.reply(200, account)
        elif self.server.model_favorites and fixture and (body := organization_response(path, ACCOUNT)):
            self.reply(200, body)
        else:
            self.reply(404)


def free_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]

def terminate(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()

def ready(child, label, pattern):
    end = time.monotonic() + 15
    received = b""
    while time.monotonic() < end:
        reading, _, _ = select.select([child.stdout], [], [], end - time.monotonic())
        if not reading:
            break
        chunk = os.read(child.stdout.fileno(), 65536)
        if not chunk:
            break
        received += chunk
        matched = re.search(pattern, received, re.M)
        if matched:
            return matched.group(1).decode()
    raise RuntimeError(f"{label} readiness failed (exit status {child.poll()})")


def tab_state(database):
    with contextlib.closing(sqlite3.connect(database)) as db:
        active, = (value for value, in db.execute("SELECT active_session_id FROM workspaces"))
        rows = db.execute("SELECT id, is_hidden, closed_at IS NOT NULL FROM sessions").fetchall()
        assert all(bool(hidden) == bool(closed) for _, hidden, closed in rows)
        closed_tabs = {chat for chat, hidden, _ in rows if hidden}
        assert active not in closed_tabs and len(closed_tabs) == 2
        return active, closed_tabs


def open_tab_state(database, state, provider_turns, approval_replies=0, cancels=0, chat_count=2, steers=0):
    with contextlib.closing(sqlite3.connect(database)) as db:
        active, = (value for value, in db.execute("SELECT active_session_id FROM workspaces WHERE active_session_id IS NOT NULL"))
        chats = {chat for chat, in db.execute("SELECT id FROM sessions WHERE NOT is_hidden AND closed_at IS NULL")}
        assert db.execute("SELECT count(*) FROM sessions").fetchone() == (chat_count,)
        if provider_turns == 0:
            assert db.execute("SELECT count(*) FROM session_messages").fetchone() == (0,)
    with contextlib.closing(sqlite3.connect(state)) as db:
        expected = {"workspace": 1, "chat": chat_count}
        if provider_turns:
            expected["turn"] = provider_turns
        if cancels:
            expected["cancel"] = cancels
        if steers:
            expected["steer"] = steers
        if approval_replies:
            expected["approval-reply"] = approval_replies
        assert dict(db.execute("SELECT kind, count(*) FROM commands GROUP BY kind")) == expected
        mapped = {json.loads(result)["thread"]["id"] for result, in db.execute(
            "SELECT result FROM commands WHERE kind = 'chat'")}
    assert len(chats) == chat_count and chats == mapped and active in chats
    return active, chats


def verify_reset(database, state, original):
    previous, original_chats = original
    with contextlib.closing(sqlite3.connect(database)) as db:
        active, = (value for value, in db.execute("SELECT active_session_id FROM workspaces"))
        rows = db.execute("SELECT id, is_hidden, closed_at IS NOT NULL FROM sessions").fetchall()
        assert all(bool(hidden) == bool(closed) for _, hidden, closed in rows)
        assert {chat for chat, _, closed in rows if closed} == {previous}
        assert active not in original_chats
        chats = {chat for chat, _, _ in rows}
        assert chats == original_chats | {active}
        assert db.execute("SELECT COUNT(*) FROM session_messages").fetchone() == (0,)
    with contextlib.closing(sqlite3.connect(state)) as db:
        mapped = {json.loads(result)["thread"]["id"] for result, in db.execute(
            "SELECT result FROM commands WHERE kind = 'chat'")}
        assert mapped == chats
        assert dict(db.execute("SELECT kind, COUNT(*) FROM commands GROUP BY kind")) == {"workspace": 1, "chat": 3}


def workspace_chat_state(database):
    with contextlib.closing(sqlite3.connect(database)) as db:
        workspaces = db.execute("SELECT id, workspace_path FROM workspaces ORDER BY id").fetchall()
        chats = db.execute("SELECT id, workspace_id FROM sessions ORDER BY id").fetchall()
    return workspaces, chats


def verify_transcript(database, state, agent, variant, tabs):
    active, closed = tabs
    expected_turns = 2 if variant == "send" else 1
    with contextlib.closing(sqlite3.connect(state)) as db:
        chats = {json.loads(result)["thread"]["id"] for result, in db.execute(
            "SELECT result FROM commands WHERE kind = 'chat'")}
        turns = [json.loads(result)["thread"] for result, in db.execute(
            "SELECT result FROM commands WHERE kind = 'turn' ORDER BY rowid")]
    assert len(chats) == 3 and chats == closed | {active}
    assert len(turns) == expected_turns and turns[0] in closed
    if variant == "send":
        assert turns[1] == active
    else:
        with contextlib.closing(sqlite3.connect(database)) as db:
            assert db.execute("SELECT count(*) FROM session_messages WHERE session_id=?", (active,)).fetchone() == (0,)
    threads = (agent / "transcript-threads.log").read_text().splitlines()
    assert len(threads) == len(set(threads)) == expected_turns
    return expected_turns


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--transparent", action="store_true", help="route the original app endpoint through the macOS PF lease")
    parser.add_argument("seed", type=Path)
    parser.add_argument("binaries", type=Path)
    parser.add_argument("service", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--quota-unavailable", action="store_true")
    scenarios = parser.add_mutually_exclusive_group()
    scenarios.add_argument("--closed-transcript", choices=("send", "remove"))
    scenarios.add_argument("--message-menus", action="store_true")
    scenarios.add_argument("--tab-drafts", action="store_true")
    scenarios.add_argument("--assistant-fork", action="store_true")
    scenarios.add_argument("--workspace-fork", action="store_true")
    scenarios.add_argument("--claude-usage", action="store_true")
    scenarios.add_argument("--claude-controls", action="store_true")
    scenarios.add_argument("--codex-controls", action="store_true")
    scenarios.add_argument("--approval-settings", action="store_true")
    scenarios.add_argument("--composer-controls", action="store_true")
    scenarios.add_argument("--codex-loadout", choices=LOADOUT_MODES)
    scenarios.add_argument("--terminal-attachment", action="store_true")
    scenarios.add_argument("--terra-default", action="store_true", help="send and reopen in a chat configured to default to Terra")
    scenarios.add_argument("--snippets", choices=snippet_fixture.MODES)
    scenarios.add_argument("--mcp-status", choices=MCP_MODES)
    scenarios.add_argument("--voice", action="store_true", help="compare speech denial, cancellation and send")
    scenarios.add_argument("--todo-mention", action="store_true", help="verify the Todos mention reads the checkout file")
    scenarios.add_argument("--linked-context", action="store_true")
    scenarios.add_argument("--issue-picker", choices=issue_picker.MODES)
    scenarios.add_argument("--composer-attachments", action="store_true")
    scenarios.add_argument("--file-tree", action="store_true")
    scenarios.add_argument("--file-mentions", action="store_true")
    scenarios.add_argument("--task-list", action="store_true")
    scenarios.add_argument("--plan-approval", action="store_true")
    scenarios.add_argument("--plan-feedback", action="store_true")
    scenarios.add_argument("--plan-handoff-send", action="store_true")
    scenarios.add_argument("--plan-handoff", action="store_true")
    scenarios.add_argument("--steering", choices=STEERING_MODES, help="compare one steer through RCA and restart")
    scenarios.add_argument("--sonnet-reconnect", action="store_true", help="drop one Sonnet connection and verify the completed transcript after restart")
    scenarios.add_argument("--agent-retry", choices=agent_retry_fixture.MODES, help="compare Retry and reopen through RCA")
    scenarios.add_argument("--queue-failure", action="store_true", help="verify failed-queue recovery and restart")
    scenarios.add_argument("--queue-delivery", action="store_true", help="verify reordered automatic delivery and restart")
    scenarios.add_argument("--queue-resume", action="store_true")
    scenarios.add_argument("--queue-scope", action="store_true", help="compare queue isolation across two tabs and restart")
    scenarios.add_argument("--tab-reset", action="store_true")
    parser.add_argument("--current-terminal", action="store_true", help="attach the active terminal screen with --terminal-attachment")
    args = parser.parse_args()
    args.plan_handoff = args.plan_handoff or args.plan_handoff_send
    queue_resume = args.queue_resume or args.queue_scope
    if args.current_terminal and not args.terminal_attachment:
        parser.error("--current-terminal requires --terminal-attachment")
    root, binaries, rca_service, output = (path.resolve() for path in (args.seed, args.binaries, args.service, args.out))
    os.umask(0o077)
    tokens = json.loads((root / "profile/native/secrets.json").read_text())
    if not tokens.get("conductor_api_token", "").startswith("fx-"):
        raise ValueError("The seed profile must use the synthetic fixture account")
    resources = root / "profile/Conductor Fixture.app/Contents/Resources"
    native_binary = resources / "conductor-native-server"
    if hashlib.sha256(native_binary.read_bytes()).hexdigest() != NATIVE_SHA256:
        raise ValueError("The native server does not match the pinned fixture")
    output.mkdir()
    # The native sidecar has to fit its socket path within macOS's SUN_LEN.
    with tempfile.TemporaryDirectory(prefix="wfm-", dir="/tmp") as tmp, contextlib.ExitStack() as stack:
        folder = Path(tmp)
        repo = folder / "conductor-fixture"
        fixture = folder / "fixture"
        subprocess.run(["cp", "-cR", str(root / "profile"), str(fixture)], check=True)
        fixture.chmod(0o700)
        worktrees = fixture / "renderer/conductor/workspaces/conductor-fixture"
        worktrees.mkdir(parents=True, exist_ok=True)
        subprocess.run(["git", "clone", "--shared", "--quiet", "-b", "fixture-target", str(root / "conductor-fixture"), str(repo)], check=True)

        def cleanup():
            proc = subprocess.run(["git", "-C", str(repo), "worktree", "list", "--porcelain"],
                                  check=True, capture_output=True, text=True)
            for ln in proc.stdout.splitlines():
                if not ln.startswith("worktree "):
                    continue
                tree = Path(ln.removeprefix("worktree ")).resolve()
                if tree != repo.resolve():
                    assert tree.is_relative_to(worktrees.resolve())
                    subprocess.run(["git", "-C", str(repo), "worktree", "remove", "--force", str(tree)], check=True)
            assert subprocess.check_output(["git","-C",str(repo),"worktree","list","--porcelain"],text=True).count("worktree ") == 1

        stack.callback(cleanup)
        agent = folder / "agent"
        agent.mkdir()
        shutil.copy2(HERE / "queue-resume-agent/thread.json", agent)
        provider_fixture = "queue-resume-agent" if queue_resume or args.steering or args.queue_delivery or args.queue_failure or args.mcp_status or args.agent_retry in ("codex", "new-chat") else "mapper-agent"
        shutil.copy2(HERE / provider_fixture / "codex", agent)
        if args.agent_retry in ("codex", "new-chat"):
            (agent / "codex-retry").write_text(args.agent_retry)
        if args.agent_retry == "claude":
            shutil.copy2(HERE / "claude-retry-agent/claude", agent)
        if args.sonnet_reconnect:
            shutil.copy2(HERE / "claude-queue-agent/claude", agent)
            (agent / "sonnet-reconnect").touch()
        if args.steering:
            (agent / "steering-prompt").write_text(steering_prompt(args.steering))
        if args.queue_delivery:
            (agent / "queue-delivery").touch()
        if args.mcp_status:
            (agent / "mcp-status-mode").write_text(args.mcp_status)
        if args.claude_usage or args.claude_controls or args.approval_settings or args.composer_controls or args.codex_loadout == "replace-agent":
            shutil.copy2(HERE / "mapper-agent/claude", agent)
        if args.claude_controls:
            claude_controls_proof.configure(agent)
        if args.codex_controls:
            codex_controls_proof.configure(agent, mapper=True)
        if args.approval_settings or args.composer_controls:
            (agent / "claude-signed-out").touch()
        if args.closed_transcript or args.assistant_fork or args.workspace_fork:
            (agent / "closed-transcript").touch()
        if args.workspace_fork:
            (agent / "workspace-fork").touch()
            support = fixture / "renderer/Library/Application Support/com.conductor.app/bin"
            support.mkdir(parents=True, exist_ok=True)
            for name in ("checkpointer.sh", "git-busy-check.sh"):
                shutil.copy2(resources / "bin" / name, support / name)
        if args.message_menus:
            (agent / "message-menus").touch()
        if args.terra_default:
            (agent / "verify-terra-default").touch()
        if args.codex_loadout:
            configure_loadout_provider(agent, args.codex_loadout)
        if args.terminal_attachment:
            (agent / "terminal-attachment").touch()
            if args.current_terminal:
                (agent / "current-terminal-attachment").touch()
        attachment_config = composer_attachments.configure(agent) if args.composer_attachments else None
        if args.file_tree:
            (agent / "file-tree").touch()
        if args.task_list:
            (agent / "task-list").touch()
        if args.plan_approval or args.plan_handoff or args.plan_feedback:
            (agent / "plan-approval").touch()
        if args.plan_feedback:
            (agent / "plan-feedback").touch()
        if args.plan_handoff_send:
            (agent / "plan-handoff-send").touch()
        if args.quota_unavailable:
            (agent / "quota-unavailable").touch()
        quota = "unavailable" if args.quota_unavailable else "available"
        homes = {"service": folder / "service", "executor": folder / "executor", "native": fixture / "native"}
        for label in ("service","executor"):
            homes[label].mkdir()
        native_db = homes["native"] / "conductor.db"
        with contextlib.closing(sqlite3.connect(native_db)) as db, db:
            assert db.execute("SELECT COUNT(*) FROM workspaces").fetchone() == (0,)
            project, = db.execute("SELECT id FROM repos WHERE name='conductor-fixture'").fetchone()
            db.execute("UPDATE repos SET root_path=?, remote_url=? WHERE id=?", (str(repo), str(root / "conductor-fixture"), project))
            db.executemany("INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))", [
                ("codex_executable_path", str(agent / "codex")),
                ("local_control_plane_enabled", "false"),
                *([("default_model", "gpt-5.6-terra")] if args.terra_default else []),
                *(QUEUE_SETTINGS.items() if queue_resume or args.steering or args.queue_delivery or args.queue_failure else []),
            ])
        if args.queue_scope or args.steering or args.queue_delivery or args.queue_failure or args.agent_retry or args.sonnet_reconnect:
            isolate_queue_scope(native_db, steering=args.steering)
        if args.voice:
            voice_fixture.configure(native_db, agent)
        if args.todo_mention:
            todo_fixture.configure(repo, agent, native_db)
        linked_config = linked_context.configure(native_db, repo, worktrees, agent) if args.linked_context else None
        env = {"PATH": os.environ["PATH"], "TMPDIR": str(folder), "WF_TEST_OUTPUT_DIR": str(folder)}

        def start(label, binary, args, extra, *, pipe_input=False, pipe_output=True):
            log = stack.enter_context((folder / f"{label}.log").open("wb"))
            child = subprocess.Popen(
                [str(binary), *args], cwd=folder,
                env=env | {"HOME": str(homes.get(label, folder))} | extra,
                stdin=subprocess.PIPE if pipe_input else subprocess.DEVNULL,
                stdout=subprocess.PIPE if pipe_output else log, stderr=log, bufsize=0,
            )
            stack.callback(terminate, child)
            return child

        rca_port = free_port()
        rca_url = f"http://127.0.0.1:{rca_port}"
        shared_secret = secrets.token_hex(32)
        svc_home = homes["service"]
        provider_root = svc_home / "providers"
        service = start("service", rca_service, [], {
            "PORT": str(rca_port), "RCA_BIND": "127.0.0.1", "CHAT_AGENT_API_SECRET": shared_secret,
            "RCA_EXEC_ROOT": str(svc_home), "RCA_PROVIDERS_ROOT": str(provider_root),
        }, pipe_output=False)
        deadline = time.monotonic() + 45
        while True:
            try:
                with urllib.request.urlopen(rca_url + "/health", timeout=1) as response:
                    if response.status == 200:
                        break
            except OSError as error:
                if service.poll() is not None:
                    raise RuntimeError(f"Fixture RCA service exited before readiness (exit {service.returncode})") from error
                if time.monotonic() > deadline:
                    raise RuntimeError("Fixture RCA service did not reach readiness within 45 seconds") from error
                time.sleep(.05)
        request = urllib.request.Request(rca_url + "/agent/v1/bearers", data=b'{"label":"Conductor cassette fixture"}',
            headers={"x-bot-secret": shared_secret, "Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=5) as response:
            bearer = json.load(response)["token"]
        executor = start("executor", binaries / "rca-exec", [
            "serve", "--rca-url", rca_url, "--workspace", "fixture-repo", "--root", str(repo),
            "--worktree-base", str(worktrees), "--secret-env", "C1_FIXTURE_EXEC_SECRET",
        ], {"C1_FIXTURE_EXEC_SECRET": shared_secret, "GIT_CONFIG_NOSYSTEM": "1", "PATH": os.pathsep.join((str(agent), env["PATH"]))})
        ready(executor, "executor", rb'"event"\s*:\s*"(attached)"')
        account_fixture = stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), Account))
        account_fixture.model_favorites = args.sonnet_reconnect or args.agent_retry == "claude" or args.claude_usage or args.claude_controls or args.codex_controls or args.approval_settings or args.composer_controls or bool(args.codex_loadout)
        account_fixture.issue_provider = issue_picker.IssueProvider(args.issue_picker) if args.issue_picker else None
        account_fixture.snippets = snippet_fixture.Snippets(args.snippets) if args.snippets else None
        account_fixture.loadout_share = LoadoutShare() if args.codex_loadout == "share" else None
        account_thread = Thread(target=account_fixture.serve_forever, daemon=True)
        account_thread.start()
        stack.callback(account_fixture.shutdown)
        account_addr = f"127.0.0.1:{account_fixture.server_port}"
        if args.snippets:
            snippet_fixture.configure(args.snippets, homes["native"], native_db, agent, f"http://{account_addr}")
        if args.issue_picker:
            issue_picker.configure(args.issue_picker, homes["native"], native_db, agent)
        if account_fixture.model_favorites:
            favorites = codex_loadout_favorites(args.codex_loadout)
            if args.claude_usage or args.agent_retry == "claude" or args.sonnet_reconnect:
                favorites[1] = ("claude", "sonnet-4-6")
            if args.claude_controls:
                favorites = claude_controls_proof.FAVORITES
            configure_model_favorites(homes["native"], native_db, agent, f"http://{account_addr}", favorites)

        native_token = secrets.token_hex(32)
        native_settings = {f"CONDUCTOR_APP_{kind}_DIR": str(homes["native"]) for kind in ("DATA", "CONFIG", "LOG")}
        native_settings.update(CONDUCTOR_APP_IDENTIFIER="com.conductor.app", CONDUCTOR_APP_VERSION="0.101.2",
                               CONDUCTOR_RESOURCE_DIR=str(resources), CONDUCTOR_APP_ORIGIN=f"http://{account_addr}", CONDUCTOR_HONEYCOMB_LOGS_DISABLED="true", CONDUCTOR_ISOLATED_TEST_MODE="1", CONDUCTOR_BINARY_MANAGER="off")
        if args.terminal_attachment:
            # The pinned app enables command detection only for zsh.
            native_settings["SHELL"] = "/bin/zsh"

        def start_native(label):
            child = start(label, native_binary, [], native_settings, pipe_input=True)
            child.stdin.write(json.dumps({"protocol":"native-server-bootstrap-v1","bearerToken":native_token}).encode()+b"\n")
            child.stdin.close()
            port = ready(child,label,rb"^NATIVE_SERVER_PORT=(\d+)")
            return child,port

        state = folder / "mapper.sqlite"
        gateway_args = ["--rca", f"127.0.0.1:{rca_port}",
                        "--project", project, "--repository", "fixture-repo", "--state", str(state)]
        gateway_env = {"CONDUCTOR_RCA_BEARER": bearer, "CONDUCTOR_NATIVE_BEARER": native_token}

        def gateway_at(label, native_port):
            gateway = start(label, binaries / "conductor-serve", ["serve", "--native", f"127.0.0.1:{native_port}",*gateway_args], gateway_env)
            listener = ready(gateway, label, rb'"listen"\s*:\s*"([^"]+)"')
            return gateway, listener

        workflow = "mapper-closed-transcript" if args.closed_transcript else "mapper"
        prepare = HERE / "mapper-composer-ready.js"
        if args.message_menus:
            workflow = "mapper-message-menus"
        if args.tab_drafts:
            workflow = "mapper-tab-drafts"
        if args.assistant_fork:
            workflow = "mapper-assistant-fork"
        if args.workspace_fork:
            workflow = "mapper-workspace-fork"
        if args.claude_usage:
            workflow = "mapper-claude-usage"
        if args.claude_controls:
            workflow = "mapper-claude-controls"
        if args.codex_controls:
            workflow = "mapper-codex-controls"
        if args.approval_settings:
            workflow = "mapper-approval-settings"
        if args.composer_controls:
            workflow = "mapper-composer-controls"
        if args.codex_loadout:
            workflow = "mapper-codex-loadout"
        if args.terminal_attachment:
            workflow = "mapper-terminal-attachment"
        if args.file_tree:
            workflow = "mapper-file-tree"
        if args.composer_attachments:
            workflow = "mapper-composer-attachments"
        if args.issue_picker:
            workflow = "mapper-issue-picker"
        if args.linked_context:
            workflow = "mapper-linked-context"
        if args.todo_mention:
            workflow = "mapper-todo-mention"
        if args.voice:
            workflow = "mapper-voice"
        if args.snippets:
            workflow = "mapper-snippets"
        if args.mcp_status:
            workflow = "mcp-status"
        if args.file_mentions:
            workflow = "mapper-file-mentions"
        if args.task_list:
            workflow = "mapper-task-list"
        if args.plan_approval:
            workflow = "mapper-plan-approval"
        if args.plan_handoff:
            workflow = "mapper-plan-handoff"
        if args.plan_feedback:
            workflow = "mapper-plan-feedback"
        if queue_resume or args.steering or args.queue_delivery or args.queue_failure:
            workflow = "mapper-queue-resume"
        if args.agent_retry:
            workflow = "agent-retry"
        if args.sonnet_reconnect:
            workflow = "mapper-sonnet-reconnect"
        if args.tab_reset:
            workflow = "mapper-tab-reset"
        if workflow == "mapper":
            (agent / "verify-medium-effort").touch()
        else:
            prepare = folder / "prepare.js"
            scripts = ["workspace-chat.js", "mapper-composer-ready.js"]
            if args.closed_transcript or args.message_menus or args.workspace_fork or args.task_list:
                scripts.append(f"{workflow}.js")
            prep = [(HERE / name).read_text().strip() for name in scripts]
            if args.plan_feedback:
                prep.append((HERE / "plan-feedback-clipboard.js").read_text().strip())
            if args.queue_failure:
                prep.append((HERE / "queue-failure.js").read_text().strip())
            if args.snippets == "team":
                prep.insert(0, "window.__wfShowAccountMenu = true")
            prepare.write_text(" && ".join(f"({expression})" for expression in prep))
        share_prepare = prepare
        if account_fixture.loadout_share:
            share_prepare = folder / "prepare-share.js"
            share = (HERE / "loadout-share.js").read_text()
            share_prepare.write_text(f"({prepare.read_text()}) && ({share})")
        attachment_prepare = prepare
        if attachment_config:
            attachment_prepare = folder / "prepare-attachments.js"
            attachment_prepare.write_text(composer_attachments.prepare(prepare.read_text(), attachment_config))
        if args.issue_picker:
            prepare.write_text(issue_picker.prepare(
                prepare.read_text(), f"http://{account_addr}", args.issue_picker,
                repo if args.issue_picker == "github" else None,
            ))
        if linked_config:
            prepare.write_text(linked_context.prepare(prepare.read_text(), linked_config))
        if args.voice:
            prepare.write_text(voice_fixture.prepare(prepare.read_text()))
        scripted_tabs = None
        scripted_workspaces = None
        scripted_loadout = None
        capture_kind = (
            "mcp" if args.mcp_status else "composer-controls" if args.composer_controls
            else "claude-controls" if args.claude_controls else "codex-controls" if args.codex_controls
            else "queue-scope" if args.queue_scope else "steering" if args.steering
            else "queue-delivery" if args.queue_delivery else "queue-failure" if args.queue_failure
            else "sonnet-reconnect" if args.sonnet_reconnect
            else "agent-retry" if args.agent_retry
            else "plan-approval" if args.plan_approval
            else "plan-handoff" if args.plan_handoff
            else "plan-feedback" if args.plan_feedback else None
        )
        for label in ("scripted", "reopened"):
            native, native_port = start_native("native-" + label)
            gateway, listener = gateway_at("gateway-" + label, native_port)
            verify_search = workflow == "mapper" and label == "reopened"
            journey = "mapper-reopened-search.lua" if verify_search else f"{workflow}-{label}.lua"
            if queue_resume:
                if args.queue_scope:
                    journey = "queue-tab-scope.lua"
                else:
                    journey = "queue-resume.lua" if label == "scripted" else "queue-history.lua"
            if args.steering:
                journey = "queue-steering.lua"
            if args.queue_delivery:
                journey = "queue-delivery.lua"
            if args.queue_failure:
                journey = "queue-failure.lua"
            if args.agent_retry:
                journey = "claude-retry.lua" if args.agent_retry == "claude" else "codex-retry.lua"
            if args.tab_reset and label == "scripted":
                journey = "workspace-chat.lua"
            if args.mcp_status:
                journey = f"mcp-status-{args.mcp_status}.lua"
            controller = None
            if (args.file_tree or args.file_mentions or args.composer_attachments or args.issue_picker == "plain" or args.voice or args.codex_controls or args.snippets in ("personal", "team")) and label == "scripted":
                controller = f"{workflow}.mjs"
            if args.steering in STEERING_KEYS and label == "scripted":
                controller = "queue-keyboard.mjs"
            scripted_prepare = attachment_prepare if attachment_config else share_prepare
            command = [str(binaries / "wf"), "mimic", "conductor", "run", "mapper", str(fixture), str(HERE / journey),
                       "--listener", listener, "--account-listener", account_addr, "--offscreen",
                       "--prepare-js", str(scripted_prepare if label == "scripted" else prepare),
                       "--out", str(output / label)]
            if args.transparent:
                command.append("--transparent")
            environment = {**os.environ, "WF_CONDUCTOR_FIXTURE_QUOTA": quota}
            if args.plan_handoff_send:
                environment["WF_CONDUCTOR_FIXTURE_PLAN_HANDOFF_SEND"] = "1"
            if args.snippets:
                environment["WF_CONDUCTOR_FIXTURE_SNIPPETS"] = args.snippets
                environment["WF_CONDUCTOR_FIXTURE_ONE_CHAT"] = "1"
            if args.mcp_status and label == "scripted":
                environment["WF_CONDUCTOR_FIXTURE_MCP_CREATE"] = "1"
                environment["WF_CONDUCTOR_FIXTURE_ONE_CHAT"] = "1"
            if args.queue_scope and label == "reopened":
                environment["WF_CONDUCTOR_FIXTURE_QUEUE_SCOPE_REOPEN"] = "1"
            if args.steering:
                environment["WF_CONDUCTOR_FIXTURE_STEERING"] = args.steering
                if label == "reopened":
                    environment["WF_CONDUCTOR_FIXTURE_STEERING_REOPEN"] = "1"
            if args.queue_delivery:
                environment["WF_CONDUCTOR_FIXTURE_QUEUE_DELIVERY"] = str(agent)
                if label == "reopened":
                    environment["WF_CONDUCTOR_FIXTURE_QUEUE_DELIVERY_REOPEN"] = "1"
            if args.agent_retry:
                environment["WF_CONDUCTOR_FIXTURE_AGENT_RETRY"] = args.agent_retry
                environment["WF_CONDUCTOR_FIXTURE_RETRY_MAPPED"] = "1"
                if label == "reopened":
                    environment["WF_CONDUCTOR_FIXTURE_RETRY_REOPEN"] = "1"
            if args.queue_failure and label == "reopened":
                environment["WF_CONDUCTOR_FIXTURE_QUEUE_FAILURE_REOPEN"] = "1"
            if args.terra_default:
                environment["WF_CONDUCTOR_FIXTURE_CODEX_LABEL"] = "GPT-5.6 Terra"
            if args.codex_loadout:
                environment["WF_CONDUCTOR_FIXTURE_CODEX_LOADOUT"] = args.codex_loadout
            if args.issue_picker:
                environment["WF_CONDUCTOR_FIXTURE_ISSUE_PICKER"] = args.issue_picker
            if args.terminal_attachment:
                environment["SHELL"] = native_settings["SHELL"]
                if args.current_terminal:
                    environment["WF_CONDUCTOR_FIXTURE_CURRENT_TERMINAL"] = "1"
            if args.workspace_fork:
                environment["WF_CONDUCTOR_FIXTURE_CHECKOUT"] = str(repo)
            if args.closed_transcript:
                environment["WF_CONDUCTOR_FIXTURE_TRANSCRIPT"] = args.closed_transcript
            with (output / f"{label}.json").open("w") as report:
                with contextlib.ExitStack() as renderer:
                    if capture_kind:
                        proxy_address = renderer.enter_context(fixture_http.proxy(
                            "reference", output, f"http://{listener}", f"{label}-{capture_kind}",
                            mask=f"{folder.resolve()}=/fixture/trial,{folder}=/fixture/trial,{root}=/fixture/reference",
                        ))
                        command[command.index("--listener") + 1] = proxy_address.removeprefix("http://")
                    if args.sonnet_reconnect and label == "scripted":
                        upstream = int(proxy_address.rsplit(":", 1)[1])
                        relay_port = renderer.enter_context(sonnet_reconnect_fixture.relay_connection(
                            upstream, output / "relay.jsonl", agent / "reconnected",
                        ))
                        command[command.index("--listener") + 1] = f"127.0.0.1:{relay_port}"
                    input_driver = None
                    if controller:
                        inputs = [attachment_config] if attachment_config else []
                        if args.issue_picker == "plain":
                            inputs = [issue_picker.GITHUB_URL]
                        if args.snippets:
                            inputs = [args.snippets]
                        if args.steering in STEERING_KEYS:
                            inputs = [args.steering]
                        input_driver = renderer.enter_context(renderer_input(
                            HERE / controller, fixture, output / f"{label}-renderer-inputs.jsonl", *inputs,
                        ))
                    status = run_fixture(command, stdout=report, timeout=150, env=environment)
                    if status.returncode == 0 and input_driver is not None and input_driver.wait(timeout=5) != 0:
                        raise RuntimeError(f"The mapper input driver failed: {controller}")
            if status.returncode:
                if args.mcp_status:
                    for name in (f"native-{label}", f"gateway-{label}"):
                        shutil.copyfile(folder / f"{name}.log", output / f"{name}.log")
                if args.closed_transcript:
                    with contextlib.closing(sqlite3.connect(native_db)) as db:
                        statuses = [value for value, in db.execute("SELECT status FROM sessions")]
                    with contextlib.closing(sqlite3.connect(state)) as db:
                        completed = [bool(value) for value, in db.execute("SELECT finished FROM tracks")]
                    print(json.dumps({"sessionStatuses": statuses, "completedTracks": completed}), file=sys.stderr)
                error = agent / "fixture-error.log"
                if error.is_file():
                    print(error.read_text(), file=sys.stderr, end="")
                raise RuntimeError(f"{label} fixture failed (exit status {status.returncode})")
            terminate(gateway)
            if args.mcp_status:
                # Let the native companion drain its sidecar at disconnect before reusing its profile.
                if native.wait(timeout=8) != 0:
                    raise RuntimeError(f"The native companion did not exit cleanly after {label}")
            else:
                terminate(native)
            result = json.loads((output / f"{label}.json").read_text())
            assert result["ok"] and result["nativePort"] is None
            assert result["offscreen"]["offscreen"] and not result["offscreen"]["windowVisible"]
            if capture_kind:
                corpus = output / f"{label}-{capture_kind}-http-cassette"
                if not json.loads((output / f"reference-{label}-{capture_kind}-http-proof.json").read_text())["ok"]:
                    raise RuntimeError(f"Mimic could not record the {label} {capture_kind} exchange")
                subprocess.run([binaries / "wf", "mimic", "verify", corpus, "--files"], check=True, stdout=subprocess.DEVNULL)
            if workflow == "mapper":
                with contextlib.closing(sqlite3.connect(native_db)) as db:
                    assert db.execute("SELECT codex_thinking_level FROM sessions").fetchall() == [("medium",)]
            if args.closed_transcript:
                if label == "scripted":
                    scripted_tabs = tab_state(native_db)
                else:
                    assert tab_state(native_db) == scripted_tabs
            if args.workspace_fork or args.claude_usage:
                workspaces = workspace_chat_state(native_db)
                if label == "scripted":
                    scripted_workspaces = workspaces
                else:
                    assert workspaces == scripted_workspaces
            if (args.tab_drafts or args.assistant_fork or args.approval_settings or args.terminal_attachment
                    or args.file_tree or args.composer_attachments or args.file_mentions or args.task_list or args.plan_approval):
                turns = 3 if args.file_tree or args.composer_attachments else 2 if args.assistant_fork else int(args.terminal_attachment or args.task_list or args.plan_approval)
                tabs = open_tab_state(native_db, state, turns, int(args.plan_approval))
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs

            if args.linked_context or args.todo_mention or args.voice or args.snippets:
                if args.snippets:
                    turns = len(snippet_fixture.PROMPTS[args.snippets])
                else:
                    turns = 1 if args.todo_mention or args.voice else len(linked_context.PROMPTS)
                tabs = open_tab_state(native_db, state, turns, chat_count=1 if args.snippets else 2)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
            if args.mcp_status:
                is_first = label == "scripted"
                verify_mcp_provider(agent / "turns.jsonl", 2 if is_first else 4)
                proof = verify_mcp_cassette(corpus, args.mcp_status)
                (output / f"{label}-proof.json").write_text(json.dumps({**proof, "providerTurns": 0}) + "\n")
                tabs = open_tab_state(native_db, state, provider_turns=0, chat_count=1)
                if is_first:
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
            if args.issue_picker:
                turns = len(issue_picker.TURN_PROMPTS[args.issue_picker])
                tabs = open_tab_state(native_db, state, turns)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
            if args.tab_reset:
                if label == "scripted":
                    scripted_tabs = open_tab_state(native_db, state, provider_turns=0)
                else:
                    verify_reset(native_db, state, scripted_tabs)

            if queue_resume:
                verify_queue_delivery(agent / "turns.jsonl")
                tabs = open_tab_state(native_db, state, provider_turns=2, cancels=1)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
                with contextlib.closing(sqlite3.connect(native_db)) as db:
                    assert db.execute("SELECT COUNT(*) FROM session_messages_outbox").fetchone() == (0,)
                    if args.queue_scope:
                        active, _ = tabs
                        prompts = db.execute("SELECT session_id, content FROM session_messages WHERE role = 'user'").fetchall()
                        assert len(prompts) == 2 and all(chat == active for chat, _ in prompts)
                        verify_queue_scope(corpus, active=active, reopened=label == "reopened")

            if args.plan_approval:
                plan_approval_fixture.verify_wire(corpus, reopened=label == "reopened")
            if args.plan_feedback:
                tabs = open_tab_state(native_db, state, provider_turns=2, approval_replies=1)
                plan_approval_fixture.verify_provider(agent, feedback=True)
                pending_plan = plan_approval_fixture.verify_feedback_wire(corpus, reopened=label == "reopened")
                if label == "scripted":
                    scripted_tabs = tabs
                    scripted_plan = pending_plan
                else:
                    assert tabs == scripted_tabs and pending_plan == scripted_plan
            if args.plan_handoff:
                tabs = open_tab_state(native_db, state, provider_turns=1 + int(args.plan_handoff_send), approval_replies=1, cancels=1, chat_count=3)
                plan_approval_fixture.verify_provider(agent, handoff=True, sent=args.plan_handoff_send)
                plan_approval_fixture.verify_handoff_state(native_db, worktrees, sent=args.plan_handoff_send)
                plan_approval_fixture.verify_handoff_wire(corpus, reopened=label == "reopened", sent=args.plan_handoff_send)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs

            if args.sonnet_reconnect:
                tabs = open_tab_state(native_db, state, provider_turns=3)
                sonnet_reconnect_fixture.verify_provider(agent)
                sonnet_reconnect_fixture.verify_relay(output / "relay.jsonl")
                sonnet_reconnect_fixture.verify_wire(corpus, tabs[0], reopened=label == "reopened")
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs

            if args.agent_retry:
                count = 3 if args.agent_retry == "new-chat" else 2
                tabs = open_tab_state(native_db, state, provider_turns=agent_retry_fixture.PROVIDER_TURNS, chat_count=count)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
                agent_retry_fixture.verify_provider(agent, args.agent_retry, mapped=True)
                agent_retry_fixture.verify_wire(corpus, args.agent_retry, active=tabs[0], reopened=label == "reopened")

            if args.queue_failure:
                verify_queue_delivery(agent / "turns.jsonl")
                tabs = open_tab_state(native_db, state, provider_turns=2, cancels=1)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
                verify_queue_failure_wire(corpus, active=tabs[0], reopened=label == "reopened")
                with contextlib.closing(sqlite3.connect(native_db)) as db:
                    assert db.execute("SELECT COUNT(*) FROM session_messages_outbox").fetchone() == (0,)

            if args.queue_delivery:
                tabs = open_tab_state(native_db, state, provider_turns=3)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
                verify_queue_autodelivery(agent, corpus, active=tabs[0], reopened=label == "reopened")
                with contextlib.closing(sqlite3.connect(native_db)) as db:
                    assert db.execute("SELECT COUNT(*) FROM session_messages_outbox").fetchone() == (0,)

            if args.steering:
                verify_steering_provider(agent, args.steering)
                tabs = open_tab_state(native_db, state, provider_turns=1, steers=1)
                if label == "scripted":
                    scripted_tabs = tabs
                else:
                    assert tabs == scripted_tabs
                verify_steering_capture(corpus, args.steering, active=tabs[0], reopened=label == "reopened")
                with contextlib.closing(sqlite3.connect(native_db)) as db:
                    assert db.execute("SELECT COUNT(*) FROM session_messages_outbox").fetchone() == (0,)

            if args.file_mentions and label == "scripted":
                workspaces, _ = workspace_chat_state(native_db)
                (_, path), = workspaces
                checkout = Path(path).resolve(strict=True)
                assert checkout.is_relative_to(worktrees.resolve()) and (checkout / ".git").is_file()
                readme = checkout / "README.md"
                assert readme.resolve(strict=True) == readme
                assert readme.read_bytes() == (root / "conductor-fixture/README.md").read_bytes()
                missing = checkout / "README.fixture-hidden.md"
                assert not missing.exists()
                readme.rename(missing)

            if args.codex_loadout:
                loadout = verify_loadout_state(native_db, args.codex_loadout)
                provider_turns = verify_loadout_turns(agent, args.codex_loadout)
                chats = open_tab_state(native_db, state, provider_turns=provider_turns,
                                       chat_count=3 if args.codex_loadout == "reorder" else 2)
                with contextlib.closing(sqlite3.connect(state)) as db:
                    threads = {json.loads(value)["thread"] for value, in db.execute("SELECT result FROM commands WHERE kind = 'turn'")}
                assert chats[0] == loadout[0]
                assert threads == ({loadout[0]} if provider_turns else set())
                if label == "scripted":
                    scripted_loadout = (loadout, chats)
                else:
                    assert scripted_loadout == (loadout, chats)
            if args.approval_settings:
                assert approval_preferences(native_db) == {
                    "codex_tool_approval_policy": "default", "tool_approvals_enabled": "true",
                }
            if args.composer_controls:
                proof = composer_controls_proof.verify_idle(agent, native_db)
                rows = [json.loads(line) for line in (corpus / "interactions.jsonl").read_text().splitlines()]
                chats = open_tab_state(native_db, state, provider_turns=0)
                if label == "scripted":
                    scripted_tabs = chats
                    proof.update(composer_controls_proof.verify_capture(rows))
                else:
                    assert chats == scripted_tabs
                    composer_controls_proof.verify_unshared_draft(rows)
                (output / f"{label}-proof.json").write_text(json.dumps(proof) + "\n")
            if args.claude_controls or args.codex_controls:
                status_fixture = claude_controls_proof if args.claude_controls else codex_controls_proof
                proof = claude_controls_proof.verify_provider(agent, require_model=True) if args.claude_controls else codex_controls_proof.verify_provider(agent)
                chats = open_tab_state(native_db, state, provider_turns=4 if args.claude_controls else 2)
                if label == "scripted":
                    scripted_tabs = chats
                    rows = [json.loads(line) for line in (corpus / "interactions.jsonl").read_text().splitlines()]
                    proof.update(status_fixture.verify_capture(rows))
                else:
                    assert chats == scripted_tabs
                (output / f"{label}-proof.json").write_text(json.dumps(proof) + "\n")

        if args.tab_reset:
            assert not (agent / "turns.log").exists()
            print(json.dumps({"ok": True, "tabReset": True, "chats": 3, "providerTurns": 0,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.composer_controls or args.claude_controls or args.codex_controls:
            print(json.dumps({"ok": True, **proof, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.sonnet_reconnect:
            print(json.dumps({"ok": True, "providerTurns": 3, "reconnections": 1,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.agent_retry:
            print(json.dumps({"ok": True, "provider": args.agent_retry, "providerTurns": agent_retry_fixture.PROVIDER_TURNS,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.queue_failure:
            print(json.dumps({"ok": True, "providerTurns": 2, "interrupts": 1,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.queue_delivery:
            print(json.dumps({"ok": True, "providerTurns": 3, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.steering:
            print(json.dumps({"ok": True, "steering": args.steering, "providerTurns": 1, "steers": 1,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if queue_resume:
            proof = {"ok": True, "queueResume": True, "providerTurns": 2, "interrupts": 1,
                     "reopenedAfterGatewayRestart": True}
            if args.queue_scope:
                proof["queueScope"] = True
            print(json.dumps(proof), flush=True)
            return
        if args.plan_feedback:
            print(json.dumps({"ok": True, "planFeedback": True, "providerTurns": 2,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.plan_handoff:
            print(json.dumps({"ok": True, "planHandoff": True, "sent": args.plan_handoff_send,
                              "providerTurns": 1 + int(args.plan_handoff_send),
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.plan_approval:
            active, _ = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                assert db.execute("SELECT chat,finished FROM tracks").fetchall() == [(active, 1)]
                assert db.execute("SELECT method,params FROM approvals").fetchall() == [("exitPlanMode", None)]
            plan_approval_fixture.verify_provider(agent)
            workspaces, _ = workspace_chat_state(native_db)
            (_, path), = workspaces
            workspace = Path(path).resolve(strict=True)
            assert workspace.is_relative_to(worktrees.resolve())
            plan, = (workspace / ".context/plans").glob("*.md")
            assert plan.read_text().strip() == "# Verify fixture plan\n\n1. Inspect input.\n2. Verify output."
            print(json.dumps({"ok": True, "planApproval": True, "providerTurns": 2,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.file_mentions:
            assert not (agent / "turns.log").exists() and not (agent / "fixture-error.log").exists()
            print(json.dumps({"ok": True, "fileMentions": True, "providerTurns": 0,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.task_list:
            active, _ = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                turn, = (json.loads(value) for value, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'"))
            assert turn["thread"] == active
            assert (agent / "turns.log").read_text().splitlines() == ["turn/start"]
            print(json.dumps({"ok": True, "taskList": True, "providerTurns": 1,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.mcp_status:
            print(json.dumps({"ok": True, "mcpStatus": args.mcp_status, "providerTurns": 0,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.snippets:
            proof = snippet_fixture.verify_turns(agent, args.snippets)
            proof.update(account_fixture.snippets.verify())
            print(json.dumps({"ok": True, **proof, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.linked_context or args.todo_mention or args.voice:
            active, _ = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                threads = {json.loads(value)["thread"] for value, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'")}
            assert threads == {active}
            if args.voice:
                proof = {**voice_fixture.verify_turn(agent),
                         **voice_fixture.verify_shortcut(output / "scripted-renderer-inputs.jsonl")}
            elif args.todo_mention:
                proof = todo_fixture.verify_turn(agent, worktrees)
            else:
                proof = linked_context.verify_turns(agent, native_db, worktrees)
            print(json.dumps({"ok": True, **proof, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.issue_picker:
            active, _ = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                threads = {json.loads(value)["thread"] for value, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'")}
            assert threads == {active}
            turns = issue_picker.verify_turns(agent, native_db, worktrees, args.issue_picker)
            requests = account_fixture.issue_provider.verify()
            print(json.dumps({"ok": True, "providerTurns": turns, "issueRequests": requests,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.composer_attachments:
            active, _ = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                threads = {json.loads(value)["thread"] for value, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'")}
            assert threads == {active}
            proof = composer_attachments.verify(agent, worktrees, "mapper")
            print(json.dumps({"ok": True, **proof, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.file_tree:
            _, chats = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                turns = {json.loads(value)["thread"] for value, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'")}
            assert turns == chats
            from file_tree_fixture import verify_deliveries

            proof = verify_deliveries(agent, worktrees, root / "conductor-fixture", "mapper")
            print(json.dumps({"ok": True, **proof, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.terminal_attachment:
            active, _ = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                turn, = (json.loads(value) for value, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'"))
            assert turn["thread"] == active
            assert (agent / "turns.log").read_text().splitlines() == ["turn/start"]
            assert (agent / "terminal-snapshot.log").read_text().splitlines() == ["pwd"]
            print(json.dumps({"ok": True, "terminalAttachment": True, "providerTurns": 1,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.codex_loadout:
            provider_turns = verify_loadout_turns(agent, args.codex_loadout)
            proof = {"ok": True, "codexLoadout": args.codex_loadout, "providerTurns": provider_turns,
                     "reopenedAfterGatewayRestart": True}
            if account_fixture.loadout_share:
                proof.update(account_fixture.loadout_share.verify())
            print(json.dumps(proof), flush=True)
            return
        if args.approval_settings:
            assert not (agent / "turns.log").exists() and not (agent / "claude-user.log").exists()
            print(json.dumps({"ok": True, "approvalSettings": True, "providerSetupRoutes": True, "chats": 2, "providerTurns": 0,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.claude_usage:
            workspaces, chats = scripted_workspaces
            with contextlib.closing(sqlite3.connect(state)) as db:
                counts = dict(db.execute("SELECT kind, count(*) FROM commands GROUP BY kind"))
                mapped_chats = {json.loads(result)["thread"]["id"] for result, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'chat'")}
                turns = {json.loads(result)["thread"] for result, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'")}
            assert counts == {"workspace": 1, "chat": 3, "turn": 2}
            assert len(workspaces) == 1 and len(chats) == 3 and set(dict(chats)) == mapped_chats
            assert len(turns) == 2 and turns < mapped_chats
            assert (agent / "turns.log").read_text().splitlines() == ["turn/start"]
            assert (agent / "claude-user.log").read_text().splitlines() == ["sonnet-4-6"]
            print(json.dumps({"ok": True, "claudeUsage": True, "chats": 3, "codexTurns": 1, "claudeTurns": 1,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.workspace_fork:
            workspaces, chats = scripted_workspaces
            worktree_paths = {Path(value).resolve() for _, value in workspaces}
            native_chats = dict(chats)
            with contextlib.closing(sqlite3.connect(state)) as db:
                counts = dict(db.execute("SELECT kind, count(*) FROM commands GROUP BY kind"))
                mapped_chats = {json.loads(result)["thread"]["id"] for result, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'chat'")}
                turn_threads = {json.loads(result)["thread"] for result, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn'")}
                source_chat, source_turn = db.execute("SELECT chat, turn FROM tracks ORDER BY rowid LIMIT 1").fetchone()
            assert counts == {"workspace": 2, "chat": 3, "turn": 2}
            assert len(worktree_paths) == 2 and all(path.is_relative_to(worktrees.resolve()) for path in worktree_paths)
            assert len(native_chats) == 3 and native_chats.keys() == mapped_chats
            assert len(turn_threads) == 2 and turn_threads < mapped_chats
            assert len({native_chats[thread] for thread in turn_threads}) == 2
            checkpoint_text = "Synthetic checkout state from the source turn.\n"
            assert all((path / "checkpoint-fixture.txt").read_text() == checkpoint_text for path in worktree_paths)
            ref = f"refs/conductor-checkpoints/session-{source_chat}-turn-{source_turn}-end"
            saved = subprocess.check_output(["git", "-C", repo, "show", f"{ref}:checkpoint-fixture.txt"], text=True)
            assert saved == checkpoint_text
            threads = (agent / "transcript-threads.log").read_text().splitlines()
            assert len(threads) == len(set(threads)) == 2
            print(json.dumps({"ok": True, "workspaceFork": True, "worktrees": 2, "providerTurns": 2,
                              "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.assistant_fork:
            active, chats = scripted_tabs
            with contextlib.closing(sqlite3.connect(state)) as db:
                turns = [json.loads(result)["thread"] for result, in db.execute(
                    "SELECT result FROM commands WHERE kind = 'turn' ORDER BY rowid")]
            assert len(turns) == 2 and set(turns) == chats and active == turns[0]
            threads = (agent / "transcript-threads.log").read_text().splitlines()
            assert len(threads) == len(set(threads)) == 2
            print(json.dumps({"ok": True, "assistantFork": True, "chats": 2,
                              "providerTurns": 2, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.tab_drafts:
            assert not (agent / "turns.log").exists()
            print(json.dumps({"ok": True, "tabDrafts": True, "chats": 2,
                              "providerTurns": 0, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        if args.closed_transcript:
            provider_turns = verify_transcript(native_db, state, agent, args.closed_transcript, scripted_tabs)
            print(json.dumps({"ok": True, "closedTranscript": args.closed_transcript, "closedChats": 2,
                              "providerTurns": provider_turns, "reopenedAfterGatewayRestart": True}), flush=True)
            return

        with contextlib.closing(sqlite3.connect(state)) as persisted:
            writes = {kind:json.loads(result) for kind,result in persisted.execute("SELECT kind,result FROM commands")}
            counts = dict(persisted.execute("SELECT kind, count(*) FROM commands GROUP BY kind"))
            turns = {json.loads(result)["thread"] for result, in persisted.execute(
                "SELECT result FROM commands WHERE kind = 'turn'")}
        with contextlib.closing(sqlite3.connect(native_db)) as native_state:
            workspace_rows = native_state.execute("SELECT workspace_path FROM workspaces").fetchall()
            chat_ids = native_state.execute("SELECT id FROM sessions").fetchall()
        if args.message_menus:
            assert counts == {"workspace": 1, "chat": 2, "turn": 2}
            assert len(workspace_rows) == 1 and len(chat_ids) == 2
            assert turns < {chat for chat, in chat_ids} and len(turns) == 1
            assert (Path(workspace_rows[0][0]) / "checkpoint-fixture.txt").read_text() == "Synthetic checkpoint state 2\n"
        else:
            assert counts == {"workspace": 1, "chat": 1, "turn": 1}
            assert len(workspace_rows) == len(chat_ids) == 1
            assert chat_ids[0][0] == writes["chat"]["thread"]["id"] == writes["turn"]["thread"]
        expected = subprocess.check_output(["git","-C",str(repo),"rev-parse","fixture-target"],text=True).strip()
        actual = subprocess.check_output(["git","-C",workspace_rows[0][0],"rev-parse","HEAD"],text=True).strip()
        assert expected == actual == writes["workspace"]["head"]
        provider_turns = len((agent / "turns.log").read_text().splitlines())
        if args.message_menus:
            assert provider_turns == 2
            print(json.dumps({"ok": True, "messageMenus": True, "chats": 2,
                              "providerTurns": provider_turns, "reopenedAfterGatewayRestart": True}), flush=True)
            return
        assert provider_turns == 1
        print(json.dumps({"ok":True,"worktrees":1,"chats":1,"providerTurns":provider_turns,"checkout":actual,
                          "reopenedAfterGatewayRestart":True,"quota":quota}),flush=True)


if __name__ == "__main__":
    main()
