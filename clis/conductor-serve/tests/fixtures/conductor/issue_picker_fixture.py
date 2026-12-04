"""Loopback issue providers for the disposable Conductor composer journeys."""

import contextlib
import json
from pathlib import Path
import re
import sqlite3
import subprocess
import time
from urllib.parse import parse_qs, urlsplit

from cassette_fixture import write_cassette
from model_fixture import ACCOUNT


REPO = "fixture-owner/fixture-repo"
GITHUB_TOKEN = "fx-github-issue-picker"
LINEAR_TOKEN = "fx-linear-issue-picker"
TEAM = "fx-linear-team"
LINEAR_BRANCH = "fixture-linear-418"
GITHUB_URL = f"https://github.com/{REPO}/issues/418"
GITHUB = {
    "id": 418, "number": 418, "title": "Pinned GitHub issue", "state": "open",
    "html_url": GITHUB_URL, "body": "Inspect the synthetic GitHub issue body.",
    "labels": [], "assignee": None, "milestone": None,
    "updated_at": "2026-01-01T00:00:00Z",
}
PULL_REQUEST = {
    **GITHUB, "id": 419, "number": 419, "title": "Excluded GitHub pull request",
    "pull_request": {}, "html_url": f"https://github.com/{REPO}/pull/419",
}
LINEAR = {
    "id": "fx-linear-418", "identifier": "FIX-418", "title": "Pinned Linear issue",
    "description": "Inspect the synthetic Linear issue description.",
    "url": "https://linear.app/fixture/issue/FIX-418", "branchName": LINEAR_BRANCH,
    "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-01T00:00:00Z",
    "state": {"id": "fx-open", "name": "Open", "type": "started", "color": "#4488cc"},
    "assignee": None, "priority": 0, "priorityLabel": "",
    "labels": {"nodes": []}, "team": {"id": TEAM, "name": "Fixture"},
    "comments": {"nodes": []},
}
TURN_PROMPTS = {
    "github": ("Read the selected GitHub issue.", "Read issue 418 from its number."),
    "linear": ("Read the attached Linear issue.", "Read FIX-418 in the named branch."),
    "plain": (GITHUB_URL,),
}
TURN_REPLIES = {
    "github": ("Fixture read the GitHub search result.", "Fixture read issue 418 again."),
    "linear": ("Fixture read the Linear attachment.", "Fixture read FIX-418 again."),
    "plain": ("Fixture received the plain issue URL.",),
}
ATTACHMENT_PATH_RULE = {
    "kind": "token",
    "pattern": (
        r"(draft-attachments/(?:<uuid:[0-9]+>|[a-f0-9-]{36})/|"
        r"\.context(?:/|%2F)attachments(?:/|%2F))[A-Za-z0-9]{6}(/|%2F)"
        r"((?:\[GITHUB\]|%5BGITHUB%5D)-418\.md|(?:\[LINEAR\]|%5BLINEAR%5D)-FIX-418\.md)"
    ),
    "placeholder": "$1<issue-attachment-directory>$2$3",
}
WORKSPACE_PATH_RULE = {
    "kind": "token",
    "pattern": r"(/fixture/conductor/renderer/conductor/workspaces/conductor-fixture/)[a-z][a-z0-9-]+",
    "placeholder": "$1<issue-workspace>",
}
ISSUES = {"github": GITHUB, "linear": LINEAR}
MODES = tuple(TURN_PROMPTS)


def cached_account(api_token):
    user = {
        "id": ACCOUNT["id"], "name": ACCOUNT["name"], "email": ACCOUNT["email"],
        "avatarUrl": None, "createdAt": ACCOUNT["created_at"],
        "githubInstallations": [], "linearOauthToken": LINEAR_TOKEN,
    }
    return json.dumps({"apiToken": api_token, "userData": user})


def markdown_files(mode):
    issue = ISSUES[mode]
    if mode == "github":
        name = "[GITHUB]-418.md"
        heading = "#418"
        label, url, body = "GitHub", issue["html_url"], issue["body"]
    else:
        name = "[LINEAR]-FIX-418.md"
        heading = issue["identifier"]
        label, url, body = "Linear", issue["url"], issue["description"]
    markdown = (
        f"# {heading}: {issue['title']}\n\n**{label} URL:** {url}\n\n"
        f"**Status:** Open\n\n## Description\n\n{body}\n"
    )
    return {name: markdown.encode()}


def configure(mode, native, database, agent):
    path = native / "secrets.json"
    values = json.loads(path.read_text())
    token = values["conductor_api_token"]
    if not token.startswith("fx-"):
        raise ValueError("The issue picker requires a synthetic account")
    settings = [("auto_rename_new_branches", "false")]
    if mode == "github":
        values.update(gh_token=GITHUB_TOKEN, gh_pat_token=GITHUB_TOKEN)
        settings.extend([("gh_auth_method", "pat"), ("gh_token_source", "manual")])
    elif mode == "linear":
        values["cached_user_data"] = cached_account(token)
    with contextlib.closing(sqlite3.connect(database)) as db, db:
        if mode == "github":
            db.execute("UPDATE repos SET remote_url=?", (f"https://github.com/{REPO}.git",))
        db.executemany(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))", settings,
        )
    path.write_text(json.dumps(values))
    config = {"prompts": TURN_PROMPTS[mode], "replies": TURN_REPLIES[mode]}
    if mode in ISSUES:
        issue = ISSUES[mode]
        config.update(title=issue["title"], body=issue.get("body", issue.get("description")),
                      url=issue.get("html_url", issue.get("url")),
                      file="[GITHUB]-418.md" if mode == "github" else "[LINEAR]-FIX-418.md")
    (agent / "issue-picker.json").write_text(json.dumps(config))


def prepare(source, origin, mode, github_repo=None, *, restore_branch=None):
    redirect = r"""
(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke) return false;
  const invoke = bridge.invoke;
  const remoteQueries = new Set(__REMOTE_QUERIES__);
  let renamedCheckout = null;
  bridge.invoke = async function(command, args, options) {
    if (__LINEAR__ && command === "plugin:sql|select" && args.values?.length === 2 &&
        args.values[0] === args.values[1] &&
        args.query.startsWith("SELECT * FROM sessions WHERE (workspace_id IN (?,?)) AND NOT EXISTS (")) {
      args = {...args, query: args.query.replace("IN (?,?)", "IN (?)"), values: [args.values[0]]};
    }
    if (command === "execute_shell_command" && remoteQueries.size) {
      const shell = args.resourceCommand ?? "";
      if (remoteQueries.has(shell)) {
        const result = await invoke.call(this, command, args, options);
        return result.code === 0 ? {...result, stdout: __GITHUB_REMOTE__ + "\n"} : result;
      }
      if (args.command.startsWith("unset GH_HOST && export GH_TOKEN='fx-github-issue-picker' && '") &&
          shell.endsWith("/bin/gh' api rate_limit")) {
        return {code: 0, stdout: JSON.stringify({rate: {limit: 5000, remaining: 4999}}), stderr: ""};
      }
    }
    if (command === "plugin:http|fetch") {
      const config = args.clientConfig;
      const url = new URL(config.url);
      const provider = ({
        "https://api.github.com": "github",
        "https://api.linear.app": "linear",
      })[url.origin];
      if (provider) {
        const rewritten = __ORIGIN__ + "/fixture/" + provider + url.pathname + url.search;
        return invoke.call(this, command, {...args, clientConfig: {...config, url: rewritten}}, options);
      }
    }
    const result = await invoke.call(this, command, args, options);
    if (__RESTORE_BRANCH__ && command === "execute_shell_command" && result.code === 0 &&
        args.resourceCommand?.endsWith(" && git branch -m 'fixture-linear-418'")) {
      const restored = await fetch(__RESTORE_BRANCH__, {
        method: "POST",
        body: JSON.stringify(args.resourceCommand),
      });
      if (restored.status !== 204) throw new Error("The recorded fixture branch could not be restored");
      renamedCheckout = args.resourceCommand.split(" && git branch -m ")[0];
    }
    // A repeated read can replay the old placeholder after the checkout has been renamed.
    if (renamedCheckout && command === "execute_shell_command" && result?.code === 0 &&
        args.resourceCommand === renamedCheckout + " && git -c core.quotePath=false branch --show-current") {
      return {...result, stdout: "fixture-linear-418\n"};
    }
    return result;
  };
  return true;
})()
"""
    checkout_paths = sorted({str(github_repo), str(github_repo.resolve())}) if github_repo else []
    queries = [f"cd {json.dumps(path)} && git -c core.quotePath=false remote get-url 'origin'" for path in checkout_paths]
    script = (redirect.replace("__ORIGIN__", json.dumps(origin))
              .replace("__REMOTE_QUERIES__", json.dumps(queries))
              .replace("__RESTORE_BRANCH__", json.dumps(restore_branch))
              .replace("__LINEAR__", json.dumps(mode == "linear"))
              .replace("__GITHUB_REMOTE__", json.dumps(f"https://github.com/{REPO}.git")))
    return f"({source}) && ({script})"


@contextlib.contextmanager
def http_proxy(mode, output, upstream):
    ready = output / f"{mode}-issue-http-ready.json"
    cassette = output / "issue-http-cassette"
    command = ["wf-mimic", "mimic", "proxy", "record", "--set", cassette, "--upstream", upstream]
    if mode == "replay":
        command = ["wf-mimic", "mimic", "proxy", "replay", cassette, "--fail-fast"]
    command.extend(["--listen", "127.0.0.1:0", "--ready", ready])
    with subprocess.Popen(command, stdout=subprocess.PIPE) as proxy:
        try:
            deadline = time.monotonic() + 15
            while not ready.is_file():
                if proxy.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError("The issue HTTP fixture proxy did not start")
                time.sleep(0.05)
            yield "http://" + json.loads(ready.read_text())["listen"]
        finally:
            if proxy.poll() is None:
                proxy.terminate()
            try:
                stdout, _ = proxy.communicate(timeout=15)
            except subprocess.TimeoutExpired:
                proxy.kill()
                proxy.communicate()
                raise
            if stdout:
                summary = json.loads(stdout)
                fields = ("ok", "http", "mismatch_count", "upstream_connections")
                (output / f"{mode}-issue-http-proof.json").write_text(json.dumps({
                    key: summary[key] for key in fields if key in summary
                }) + "\n")


def verify_http(mode, output):
    proof = json.loads((output / f"{mode}-issue-http-proof.json").read_text())
    observed = proof["http"] if mode == "reference" else proof["http"]["matched"]
    if not proof["ok"] or not observed:
        raise ValueError(f"Issue HTTP {mode} did not serve its recorded exchanges")
    if mode == "replay" and (proof["mismatch_count"] or proof["upstream_connections"]):
        raise ValueError("Issue HTTP replay had mismatches or contacted an upstream")
    if mode == "reference":
        subprocess.run(["wf", "mimic", "verify", output / "issue-http-cassette", "--files"], check=True)
    return proof


class IssueProvider:
    def __init__(self, mode, *, offline=False):
        self.mode = mode
        self.offline = offline
        self.requests = []

    def get(self, request, reply):
        route = urlsplit(request.path)
        if not route.path.startswith("/fixture/github/"):
            return False
        if self.offline:
            self.requests.append("unexpected-live-github")
            reply(503)
            return True
        if self.mode != "github" or request.headers.get("Authorization") != f"token {GITHUB_TOKEN}":
            reply(403)
            return True
        path = route.path.removeprefix("/fixture/github")
        issues = f"/repos/{REPO}/issues"
        query = parse_qs(route.query)
        if path == "/search/issues" and query.get("q") == [f"repo:{REPO} is:issue state:open Pinned"]:
            self.requests.append("github-scoped-search")
            reply(200, {"items": [GITHUB, PULL_REQUEST]})
        elif path == f"{issues}/419":
            self.requests.append("github-pr-lookup")
            reply(200, PULL_REQUEST)
        elif path == f"{issues}/418":
            self.requests.append("github-issue-lookup")
            reply(200, GITHUB)
        elif path == issues:
            reply(200, [GITHUB, PULL_REQUEST])
        elif path == f"/repos/{REPO}/pulls":
            reply(200, [])
        elif path == "/user":
            reply(200, {"id": 1, "login": "fixture-user"})
        else:
            reply(404)
        return True

    def post(self, request, reply):
        if request.path != "/fixture/linear/graphql":
            return False
        if self.offline:
            self.requests.append("unexpected-live-linear")
            reply(503)
            return True
        if self.mode != "linear" or request.headers.get("Authorization") != LINEAR_TOKEN:
            reply(403)
            return True
        try:
            length = int(request.headers.get("Content-Length", "0"))
            if not 0 < length < 8192:
                raise ValueError("Invalid fixture request length")
            body = json.loads(request.rfile.read(length))
            operation = body["query"].split()[1].split("(")[0]
            args = body.get("variables", {})
        except (IndexError, KeyError, TypeError, ValueError):
            reply(400)
            return True
        if operation == "GetViewerId":
            data = {"viewer": {"id": "fx-linear-viewer"}}
        elif operation == "MyActiveIssues" and args == {"viewerId": "fx-linear-viewer"}:
            data = {"issues": {"nodes": [LINEAR]}}
        elif operation == "GetUserTeamIds":
            data = {"viewer": {"teamMemberships": {"nodes": [{"team": {"id": TEAM}}]}}}
        elif operation == "SearchIssuesWithTeamFilter" and args == {"query": "Pinned", "teamIds": [TEAM]}:
            self.requests.append("linear-team-search")
            data = {"searchIssues": {"nodes": [LINEAR]}}
        elif operation == "SearchIssuesWithTeamFilter" and args == {"query": LINEAR["identifier"], "teamIds": [TEAM]}:
            data = {"searchIssues": {"nodes": []}}
        elif operation == "GetIssueById" and args == {"issueId": LINEAR["identifier"]}:
            self.requests.append("linear-exact-lookup")
            data = {"issue": {**LINEAR, "branchName": "fixture-alternative-418"}}
        else:
            reply(400)
            return True
        reply(200, {"data": data})
        return True

    def verify(self):
        expected = [] if self.offline else {
            "github": ["github-scoped-search", "github-pr-lookup", "github-issue-lookup"],
            "linear": ["linear-team-search", "linear-exact-lookup"],
            "plain": [],
        }[self.mode]
        if self.requests != expected:
            raise ValueError(f"Unexpected issue provider requests: {self.requests}")
        return self.requests


def prepare_replay(source, destination, synthetic_token):
    import shutil

    rows = [json.loads(line) for line in (source / "interactions.jsonl").read_text().splitlines()]
    restored = 0
    for row in rows:
        reads = set()
        for step in row.get("steps", []):
            value = step.get("payload")
            if not isinstance(value, dict):
                continue
            if (step["dir"] == "c2s" and value.get("cmd") == "get_keychain_setting"
                    and value["args"]["key"] == "cached_user_data"):
                reads.add(step["rid"])
            if step["dir"] == "s2c" and step.get("rid") in reads:
                if not str(value.get("result")).startswith("fx-conductor-keychain-"):
                    raise ValueError("Expected the redacted fixture account")
                value["result"] = cached_account(synthetic_token)
                restored += 1
    if not restored:
        raise ValueError("The recording did not read the Linear account")
    shutil.copytree(source, destination)
    write_cassette(destination, rows)


def verify_turns(agent, database, worktrees, mode):
    entries = [json.loads(line) for line in (agent / "issue-picker.log").read_text().splitlines()]
    if [row["prompt"] for row in entries] != list(TURN_PROMPTS[mode]) or len({row["thread"] for row in entries}) != 1:
        raise ValueError("The issue attachment was not delivered once per prompt in the same chat")
    if mode == "linear":
        with contextlib.closing(sqlite3.connect(database)) as db:
            branch, path, named = db.execute("SELECT branch, workspace_path, user_set_branch_name FROM workspaces").fetchone()
        checkout = Path(path).resolve(strict=True)
        if not checkout.is_relative_to(worktrees.resolve()) or not named or branch != LINEAR_BRANCH:
            raise ValueError("The issue branch did not reach the workspace")
        actual = subprocess.check_output(["git", "-C", checkout, "branch", "--show-current"], text=True).strip()
        if actual != LINEAR_BRANCH:
            raise ValueError("The issue branch did not reach the Git checkout")
    return len(entries)


def verify_capture(cassette, mode):
    queries = []
    copies = []
    branch_requests = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        pending = {}
        for step in json.loads(line).get("steps", []):
            value = step.get("payload")
            if not isinstance(value, dict):
                continue
            command = value.get("cmd")
            if step["dir"] == "c2s" and command == "materialize_local_path_attachment":
                pending[step["rid"]] = value["args"]["destinationPath"]
            if step["dir"] == "s2c" and value.get("type") == "response" and step.get("rid") in pending:
                if value.get("ok") is not True or value.get("result") != {"kind": "written"}:
                    raise ValueError("The issue attachment copy did not get a successful reply")
                copies.append(Path(pending.pop(step["rid"])))
            if step["dir"] == "c2s" and command == "execute_shell_command":
                shell = value["args"].get("resourceCommand", "")
                if "&& git branch -m " in shell:
                    branch_requests.append(shell)
            if step["dir"] == "c2s" and command == "rpc_to_sidecar":
                envelope = json.loads(value["args"]["line"])
                if envelope.get("method") == "query":
                    queries.append(envelope["params"])
        if pending:
            raise ValueError("A copied issue attachment did not get a native reply")

    prompts = TURN_PROMPTS[mode]
    if len(queries) != len(prompts) or len({query["id"] for query in queries}) != 1:
        raise ValueError("Expected the issue sends to stay in one chat")
    if mode == "plain":
        query, = queries
        options = query["options"].get("localMessageEnrichment", {})
        if query["message"] != GITHUB_URL or query["prompt"] != GITHUB_URL or copies or any(
            options.get(key) for key in ("attachmentPaths", "attachmentFilePaths")
        ):
            raise ValueError("The plain issue URL acquired an attachment or changed")
        return {"recordedTurns": 1, "recordedCopies": 0}
    expected = "[GITHUB]-418.md" if mode == "github" else "[LINEAR]-FIX-418.md"
    if any(path.name != expected for path in copies) or len(copies) != len(prompts):
        raise ValueError("Each selected issue must copy only its Markdown attachment")
    for query, prompt, file in zip(queries, prompts, copies):
        expected_path = Path(*file.parts[-4:]).as_posix()
        references = query["options"]["localMessageEnrichment"]["attachmentPaths"]
        if references != [expected_path] or prompt not in query["prompt"]:
            raise ValueError("The issue query did not send its prompt and copied Markdown together")
    if mode == "linear" and not (
        len(branch_requests) == 1 and branch_requests[0].endswith(f"git branch -m '{LINEAR_BRANCH}'")
    ):
        raise ValueError("Linear must rename the placeholder once and preserve the named branch")
    return {"recordedTurns": len(queries), "recordedCopies": len(copies)}
