"""Synthetic account storage for the prompt snippet journeys."""

from contextlib import closing
from datetime import datetime, timedelta, timezone
import json
import re
import shutil
import sqlite3
from threading import Lock
from urllib.parse import urlsplit

from cassette_fixture import write_cassette
from model_fixture import ACCOUNT, ACCOUNT_ALIAS, MODEL_ORGANIZATION


PERSONAL = MODEL_ORGANIZATION | {"id": "fx-org-personal", "slug": "fixture-personal", "name": "Fixture Personal"}
TEAM = PERSONAL | {"id": "fx-org-snippets", "slug": "fixture-snippets", "name": "Fixture Team", "kind": "corporation"}
MODES = ("disabled", "personal", "team")
CREATED = "00000000-0000-4000-8000-000000000323"
PERSONAL_ENTRY = {"id": "00000000-0000-4000-8000-000000000321", "name": "Retained personal", "body": "Untouched personal.", "keyword": "fx"}
TEAM_ENTRY = {"id": "00000000-0000-4000-8000-000000000322", "name": "Read only team", "body": "Read only snippet.", "keyword": "fxread", "canEdit": False}
PERSONAL_CREATE = {"name": "Pinned personal", "body": "Personal first.", "keyword": "pfirst"}
PERSONAL_UPDATE = {"name": "Edited personal", "body": "Personal next.", "keyword": "pnext"}
TEAM_CREATE = {"name": "Pinned team", "body": "Team first.", "keyword": "fxold"}
TEAM_UPDATE = {"name": "Edited team", "body": "Team next.", "keyword": "fxteam"}
PROMPTS = {
    "disabled": (),
    "personal": (PERSONAL_CREATE["body"], PERSONAL_UPDATE["body"]),
    "team": (TEAM_ENTRY["body"], TEAM_CREATE["body"], TEAM_UPDATE["body"], TEAM_UPDATE["body"] + " Plus suffix."),
}
ROUTE = re.compile(r"^/(?:v1/)?(me|organizations/" + re.escape(TEAM["id"]) + r")/prompt-snippets(?:/([^/]+))?$")


def organizations(mode):
    return [TEAM] if mode == "team" else [PERSONAL]


def cached_organizations(token, origin, mode):
    keys = ("id", "slug", "name", "kind", "onboardingComplete", "newMemberOnboardingComplete",
            "plan", "entitlements", "supportsLocal")
    entries = [{key: org[key] for key in keys} for org in organizations(mode)]
    return json.dumps({"apiToken": token, "roundhouseBaseUrl": origin, "organizations": entries},
                      separators=(",", ":"))


def redirect(source, account_origin, snippet_origin, mode):
    script = """
(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke) return false;
  const invoke = bridge.invoke;
  bridge.invoke = async function(command, args, options) {
    if (__TEAM__ && command === "plugin:sql|select" &&
        args.query.startsWith("SELECT * FROM sessions WHERE (workspace_id IN (?,?))") &&
        args.values.length === 2 && args.values[0] === args.values[1]) {
      args = {...args, query: args.query.replace("IN (?,?)", "IN (?)"), values: args.values.slice(0, 1)};
    }
    if (command === "plugin:http|fetch") {
      const url = new URL(args.clientConfig.url);
      if (url.origin === __ACCOUNT__ && url.pathname.includes("/prompt-snippets")) {
        const redirected = __SNIPPETS__ + url.pathname + url.search;
        return invoke.call(this, command, {...args, clientConfig: {...args.clientConfig, url: redirected}}, options);
      }
    }
    return invoke.call(this, command, args, options);
  };
  return true;
})()
"""
    script = (script.replace("__TEAM__", json.dumps(mode == "team"))
              .replace("__ACCOUNT__", json.dumps(account_origin))
              .replace("__SNIPPETS__", json.dumps(snippet_origin)))
    return f"({source}) && ({script})"


def configure(mode, native, database, agent, origin):
    secrets = native / "secrets.json"
    values = json.loads(secrets.read_text())
    token = values["conductor_api_token"]
    if not token.startswith("fx-"):
        raise ValueError("The snippet fixture requires a synthetic account")
    values["cached_organizations_2"] = cached_organizations(token, origin, mode)
    secrets.write_text(json.dumps(values))
    settings = [
        ("roundhouse_client_url_override", origin),
        ("auto_rename_new_branches", "false"),
        ("internal_settings_enabled", "true"),
        ("feature_flag_override:conductor-internal", "false" if mode == "disabled" else "true"),
        ("internal_prompt_snippets", "true"),
        ("internal_settings_use_defaults", "false"),
    ]
    if mode == "team":
        settings.extend([("enterprise_data_privacy", "false"), ("disable_external_logging", "true")])
    with closing(sqlite3.connect(database)) as db, db:
        db.executemany(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))",
            settings,
        )
        if mode == "team":
            # Keep automatic external titles disabled while the synthetic team is selectable.
            db.execute(
                "INSERT OR REPLACE INTO repo_settings (repo_id,key,value) "
                "SELECT id,'enterprise_data_privacy','true' FROM repos WHERE name='conductor-fixture'"
            )
    (agent / "snippets.json").write_text(json.dumps(PROMPTS[mode]))


def prepare_replay(source, destination, synthetic_token, mode):
    rows = [json.loads(line) for line in (source / "interactions.jsonl").read_text().splitlines()]
    restored = 0
    for row in rows:
        reads = set()
        for step in row.get("steps", []):
            value = step.get("payload")
            if not isinstance(value, dict):
                continue
            if (step["dir"] == "c2s" and value.get("cmd") == "get_keychain_setting"
                    and value["args"]["key"] == "cached_organizations_2"):
                reads.add(step["rid"])
            if (step["dir"] == "c2s" and value.get("cmd") == "set_keychain_setting"
                    and value["args"]["key"] == "cached_organizations_2"):
                if not str(value["args"]["value"]).startswith("fx-conductor-keychain-"):
                    raise ValueError("Expected the redacted snippet cache write")
                value["args"]["value"] = cached_organizations(synthetic_token, ACCOUNT_ALIAS, mode)
            if step["dir"] == "s2c" and step.get("rid") in reads:
                if not str(value.get("result")).startswith("fx-conductor-keychain-"):
                    raise ValueError("Expected the redacted snippet organization cache")
                value["result"] = cached_organizations(synthetic_token, ACCOUNT_ALIAS, mode)
                restored += 1
    if not restored:
        raise ValueError("The recording did not read the snippet organization cache")
    shutil.copytree(source, destination)
    write_cassette(destination, rows)


class Snippets:
    def __init__(self, mode, *, offline=False):
        self.mode = mode
        self.offline = offline
        self.lock = Lock()
        self.personal = {PERSONAL_ENTRY["id"]: PERSONAL_ENTRY.copy()}
        self.team = {TEAM_ENTRY["id"]: TEAM_ENTRY.copy()}
        self.mutations = []
        self.listed = set()
        self.expiry = (datetime.now(timezone.utc) + timedelta(hours=1)).isoformat()

    def handle(self, request, reply):
        path = urlsplit(request.path).path
        auth_exchange = path == "/auth/exchange" and request.command == "POST"
        auth_refresh = path == "/auth/refresh" and request.command == "POST"
        membership = any(path.endswith(f"/organizations/{org['id']}/members") for org in (TEAM, PERSONAL))
        organization_list = path.rstrip("/").endswith("/organizations")
        if not (auth_exchange or auth_refresh or membership or organization_list or "/prompt-snippets" in path):
            return False
        auth = request.headers.get("Authorization", request.headers.get("Conductor-Token", ""))
        if auth_refresh:
            try:
                size = int(request.headers.get("Content-Length", "0"))
                if not 0 < size < 4096:
                    raise ValueError("Invalid fixture token refresh length")
                auth = "Bearer " + json.loads(request.rfile.read(size))["refreshToken"]
            except (TypeError, ValueError, KeyError):
                reply(400)
                return True
        if not auth.startswith("Bearer fx-"):
            reply(403)
            return True
        if self.offline and "/prompt-snippets" in path:
            self.mutations.append(("unexpected-live-http", path))
            reply(503)
            return True
        if auth_exchange or auth_refresh:
            result = {"accessToken": "fx-snippet-access", "accessTokenExpiresAt": self.expiry}
            if auth_exchange:
                result["refreshToken"] = "fx-snippet-refresh"
            reply(200, result)
            return True
        if membership:
            reply(200, {"members": [{
                "id": ACCOUNT["id"], "name": ACCOUNT["name"], "email": ACCOUNT["email"],
                "createdAt": ACCOUNT["created_at"], "role": "owner",
            }]})
            return True
        if organization_list and request.command == "GET":
            reply(200, {"organizations": organizations(self.mode)})
            return True
        route = ROUTE.fullmatch(path)
        if not route:
            reply(404)
            return True
        scope, entry = route.groups()
        team = scope != "me"
        entries = self.team if team else self.personal
        method = request.command
        with self.lock:
            if method == "GET" and entry is None:
                self.listed.add("team" if team else "personal")
                reply(200, {"snippets": list(entries.values())})
                return True
            if (method not in ("POST", "PUT", "DELETE")
                    or self.mode != ("team" if team else "personal")
                    or (method == "POST" and entry is not None)
                    or (method != "POST" and entry != CREATED)):
                reply(403)
                return True
            body = None
            if method != "DELETE":
                try:
                    size = int(request.headers.get("Content-Length", "0"))
                    if not 0 < size < 4096:
                        raise ValueError("Invalid fixture request length")
                    body = json.loads(request.rfile.read(size))
                except (TypeError, ValueError):
                    reply(400)
                    return True
                expected = (TEAM_CREATE if method == "POST" else TEAM_UPDATE) if team else (
                    PERSONAL_CREATE if method == "POST" else PERSONAL_UPDATE
                )
                if body != expected:
                    self.mutations.append(("unexpected-body", body))
                    reply(422)
                    return True
            if (CREATED in entries) == (method == "POST"):
                reply(409)
                return True
            self.mutations.append((method, scope, CREATED, body))
            if method == "DELETE":
                entries.pop(CREATED)
                reply(200, {"ok": True, "snippetId": CREATED})
            else:
                value = {"id": CREATED, **body}
                if team:
                    value["canEdit"] = True
                entries[CREATED] = value
                reply(200, {"snippet": value})
        return True

    def verify(self):
        if self.offline or self.mode == "disabled":
            expected = []
        elif self.mode == "personal":
            expected = [("POST", "me", CREATED, PERSONAL_CREATE),
                        ("PUT", "me", CREATED, PERSONAL_UPDATE),
                        ("DELETE", "me", CREATED, None)]
        else:
            scope = f"organizations/{TEAM['id']}"
            expected = [("POST", scope, CREATED, TEAM_CREATE),
                        ("PUT", scope, CREATED, TEAM_UPDATE),
                        ("DELETE", scope, CREATED, None)]
        if (self.mutations != expected or self.personal != {PERSONAL_ENTRY["id"]: PERSONAL_ENTRY}
                or self.team != {TEAM_ENTRY["id"]: TEAM_ENTRY}):
            raise ValueError("The snippet account did not preserve the expected entries and changes")
        required = {"personal", "team"} if self.mode == "team" else {"personal"}
        if not self.offline and self.mode != "disabled" and not required.issubset(self.listed):
            raise ValueError("The fixture did not load the expected snippet lists")
        if (self.offline or self.mode == "disabled") and self.listed:
            raise ValueError("The fixture unexpectedly loaded a live snippet list")
        return {"snippetMutations": len(expected), "lists": sorted(self.listed)}


def verify_turns(agent, mode):
    path = agent / "snippet-turns.jsonl"
    rows = [json.loads(line) for line in path.read_text().splitlines()] if path.is_file() else []
    if [row["prompt"] for row in rows] != list(PROMPTS[mode]) or len({row["thread"] for row in rows}) != bool(rows):
        raise ValueError("The inserted snippet texts did not reach one provider thread in order")
    return {"providerTurns": len(rows)}


def verify_capture(cassette, mode):
    queries = []
    for line in (cassette / "interactions.jsonl").read_text().splitlines():
        for step in json.loads(line).get("steps", []):
            value = step.get("payload")
            if step["dir"] == "c2s" and isinstance(value, dict) and value.get("cmd") == "rpc_to_sidecar":
                envelope = json.loads(value["args"]["line"])
                if envelope.get("method") == "query":
                    queries.append(envelope["params"])
    if ([row["message"] for row in queries] != list(PROMPTS[mode])
            or len({row["id"] for row in queries}) != bool(queries)):
        raise ValueError("The native sends did not carry only the expected snippet texts")
    return {"recordedTurns": len(queries)}
