"""Seed and serve synthetic model favorites for the desktop fixture."""

from collections import Counter
import contextlib
import json
import shutil
import sqlite3

from cassette_fixture import write_cassette


ACCOUNT_ALIAS = "/fixture/account"
ACCOUNT = {
    "id": "fx-user-id-1",
    "name": "Fixture User",
    "email": "fx-fixture-email",
    "avatar_url": None,
    "created_at": "2026-01-01T00:00:00Z",
    "github_installations": [],
    "github_username": "fixture-user",
    "requires_tool_approvals": False,
}


MODEL_ORGANIZATION = {
    "id": "fx-org-loadout", "slug": "fixture-loadout", "name": "Fixture Loadouts",
    "kind": "personal", "supportsLocal": True, "onboardingComplete": True,
    "newMemberOnboardingComplete": True, "plan": "free", "entitlements": [],
}


SOL_FAVORITE = "00000000-0000-4000-8000-000000000200"
TERRA_FAVORITE = "00000000-0000-4000-8000-000000000201"


def organization_cache(token, account_origin):
    if not token.startswith("fx-"):
        raise ValueError("The model fixture requires a synthetic account")
    return json.dumps({
        "apiToken": token, "roundhouseBaseUrl": account_origin, "organizations": [MODEL_ORGANIZATION],
    })


def organization_response(path, account):
    if path.rstrip("/").endswith("/organizations"):
        return {"organizations": [MODEL_ORGANIZATION]}
    if path.endswith(f"/organizations/{MODEL_ORGANIZATION['id']}/members"):
        return {"members": [{
            "id": account["id"], "name": account["name"], "email": "fixture@example.test",
            "createdAt": account["created_at"],
        }]}
    return None


def configure_model_favorites(native_home, database, agent, account_origin, favorites):
    secrets_file = native_home / "secrets.json"
    values = json.loads(secrets_file.read_text())
    token = values["conductor_api_token"]
    values["cached_organizations_2"] = organization_cache(token, account_origin)
    secrets_file.write_text(json.dumps(values))
    with contextlib.closing(sqlite3.connect(database)) as db, db:
        db.executemany(
            "INSERT OR REPLACE INTO settings (key,value,created_at,value_changed_at,updated_at) "
            "VALUES (?, ?, datetime('now'), datetime('now'), datetime('now'))",
            [("claude_executable_path", str(agent / "claude")), ("default_model", "gpt-5.6-sol"),
             ("roundhouse_client_url_override", account_origin)],
        )
        for position, (provider, model) in enumerate(favorites):
            configuration = json.dumps({
                "type": "built-in", "agent": provider, "model": model, "thinkingLevel": "medium", "fastMode": False,
            })
            db.execute(
                "INSERT INTO favorite_models (organization_id,user_id,id,position,configuration,created_at) "
                "VALUES (?,?,?,?,?,datetime('now'))",
                (MODEL_ORGANIZATION["id"], ACCOUNT["id"], f"00000000-0000-4000-8000-00000000020{position}",
                 position, configuration),
            )

def prepare_model_replay(source, destination, synthetic_token, verify_capture):
    rows = [json.loads(line) for line in (source / "interactions.jsonl").read_text().splitlines()]
    verify_capture(rows)
    restored = 0
    for row in rows:
        reads = set()
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if (step["dir"] == "c2s" and payload.get("cmd") == "get_keychain_setting"
                    and payload["args"]["key"] == "cached_organizations_2"):
                reads.add(step["rid"])
            if step["dir"] == "s2c" and step.get("rid") in reads:
                if not str(payload.get("result")).startswith("fx-conductor-keychain-"):
                    raise ValueError("Expected a redacted organization cache")
                payload["result"] = organization_cache(synthetic_token, ACCOUNT_ALIAS)
                restored += 1
    if restored != 1:
        raise ValueError("Expected one redacted organization cache response")
    shutil.copytree(source, destination)
    write_cassette(destination, rows)


def approval_preferences(database):
    with contextlib.closing(sqlite3.connect(database)) as db:
        return dict(db.execute(
            "SELECT key,value FROM settings WHERE key IN "
            "('codex_tool_approval_policy', 'tool_approvals_enabled')"
        ))

def verify_approval_capture(rows):
    writes = []
    for row in rows:
        requests = {}
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "plugin:sql|execute":
                values = payload["args"].get("values", [])
                if len(values) == 2 and values[0] in ("codex_tool_approval_policy", "tool_approvals_enabled"):
                    requests[step["rid"]] = values
            if (step["dir"] == "s2c" and payload.get("type") == "response"
                    and payload.get("ok") is True and step.get("rid") in requests):
                writes.append(requests[step["rid"]])
    if writes != [
        ["codex_tool_approval_policy", "always_approve"],
        ["codex_tool_approval_policy", "default"],
        ["tool_approvals_enabled", "true"],
    ]:
        raise ValueError("Expected acknowledged Codex and Claude approval choices in order")

def codex_loadout_favorites(mode):
    sol = ("codex", "gpt-5.6-sol")
    return [sol] if mode == "drag-add" else [sol, ("codex", "gpt-5.6-terra")]


LOADOUT_EDITS = {
    "replace-model": {"agent": "codex", "model": "gpt-5.6-luna", "thinkingLevel": "medium", "fastMode": False},
    "replace-agent": {"agent": "claude", "model": "fable-5-2"},
    "effort-fast": {"agent": "codex", "model": "gpt-5.6-terra", "thinkingLevel": "high", "fastMode": True},
}
LOADOUT_MODES = ("select", "drag-add", "shortcut", "remove", "reorder", "share", *LOADOUT_EDITS)
LOADOUT_DRAFT = "Keep this Sol draft."
REORDER_PROMPT = "Use the reordered Terra default."


LOADOUT_SHORTCUT_TURNS = [
    {"model": "gpt-5.6-sol", "prompt": "Use the first loadout.", "reply": "Fixture used Sol."},
    {"model": "gpt-5.6-terra", "prompt": "Use the second loadout.", "reply": "Fixture used Terra."},
]


def configure_loadout_provider(agent, mode):
    if mode in ("remove", "replace-agent", "share"):
        return
    if mode == "reorder":
        (agent / "loadout-turns.json").write_text(json.dumps([{
            "model": "gpt-5.6-terra", "effort": "medium", "fast": False,
            "prompt": REORDER_PROMPT, "reply": "Fixture used the Terra default.",
        }]))
        return
    if mode in LOADOUT_EDITS:
        config = LOADOUT_EDITS[mode]
        (agent / "loadout-turns.json").write_text(json.dumps([{
            "model": config["model"], "effort": config["thinkingLevel"],
            "fast": config["fastMode"], "prompt": LOADOUT_DRAFT,
            "reply": "Fixture used the edited loadout.",
        }]))
        return
    (agent / "verify-medium-effort").touch()
    if mode == "shortcut":
        (agent / "loadout-turns.json").write_text(json.dumps(LOADOUT_SHORTCUT_TURNS))
    else:
        (agent / "verify-terra-default").touch()


def verify_loadout_turns(agent, mode):
    expected = {"shortcut": 2, "remove": 0, "replace-agent": 0, "share": 0}.get(mode, 1)
    log = agent / "turns.log"
    turns = log.read_text().splitlines() if log.is_file() else []
    if turns != ["turn/start"] * expected or (agent / "claude-user.log").exists():
        raise ValueError(f"Expected {expected} Codex fixture turns and zero Claude turns")
    if mode == "shortcut":
        threads = (agent / "loadout-threads.log").read_text().splitlines()
        if len(threads) != expected or len(set(threads)) != 1:
            raise ValueError("The provider conversation changed when switching models")
    return expected


def verify_loadout_state(database, mode):
    with contextlib.closing(sqlite3.connect(database)) as db:
        favorites = db.execute(
            "SELECT id,position,configuration FROM favorite_models WHERE organization_id=? ORDER BY position",
            (MODEL_ORGANIZATION["id"],),
        ).fetchall()
        active, = (value for value, in db.execute("SELECT active_session_id FROM workspaces"))
        sessions = db.execute("SELECT id, model, codex_thinking_level FROM sessions").fetchall()
        if mode in ("remove", "replace-agent", "share") and db.execute("SELECT COUNT(*) FROM session_messages").fetchone() != (0,):
            raise ValueError("The loadout journey must leave both chats unsent")
    models = [(pos, json.loads(configuration)["model"]) for _, pos, configuration in favorites]
    expected = [(0, "gpt-5.6-sol")]
    edit = LOADOUT_EDITS.get(mode)
    if mode != "remove":
        expected.append((1, edit["model"] if edit else "gpt-5.6-terra"))
    if mode == "reorder":
        expected = [(0, "gpt-5.6-terra"), (1, "gpt-5.6-sol")]
        ids = tuple(favorite[0] for favorite in favorites)
        expected_chats = {("gpt-5.6-sol", "medium"): 2, ("gpt-5.6-terra", "medium"): 1}
        if models != expected or ids != (TERRA_FAVORITE, SOL_FAVORITE):
            raise ValueError("Reordering must keep the original favorites and put Terra first")
        if Counter((model, effort) for _, model, effort in sessions) != expected_chats or (
                active, "gpt-5.6-terra", "medium") not in sessions:
            raise ValueError(f"Expected two original Sol tabs and a new active Terra tab: {sessions}")
        return active, ids
    if models != expected:
        raise ValueError(f"Unexpected favorites after {mode}: {models}")
    ids = tuple(favorite[0] for favorite in favorites)
    if ids[0] != SOL_FAVORITE:
        raise ValueError("The original Sol favorite was replaced")
    if mode not in ("remove", "drag-add") and ids[1] != TERRA_FAVORITE:
        raise ValueError("The original Terra favorite was replaced")
    if mode == "share" and any(
        (config["agent"], config["thinkingLevel"], config["fastMode"]) != ("codex", "medium", False)
        for config in (json.loads(row[2]) for row in favorites)
    ):
        raise ValueError("Sharing changed the saved favorite settings")
    if edit:
        sol = json.loads(favorites[0][2])
        secondary = json.loads(favorites[1][2])
        if (sol["agent"], sol["thinkingLevel"], sol["fastMode"]) != ("codex", "medium", False):
            raise ValueError("The default Sol settings changed")
        if any(secondary.get(key) != value for key, value in edit.items()):
            raise ValueError(f"The secondary favorite does not match {mode}")
    active_model = "gpt-5.6-sol" if mode in ("replace-agent", "share") else expected[-1][1]
    effort = "high" if mode == "effort-fast" else "medium"
    if len(sessions) != 2 or (active, active_model, effort) not in sessions:
        raise ValueError(f"Expected {active_model} at {effort} in the existing active tab")
    return active, ids


def verify_loadout_capture(rows, mode):
    sessions = []
    queries = []
    for row in rows:
        for step in row.get("steps", []):
            payload = step.get("payload")
            if step["dir"] != "c2s" or not isinstance(payload, dict) or payload.get("type") != "invoke":
                continue
            command, args = payload["cmd"], payload["args"]
            if command == "plugin:sql|execute" and args["query"].startswith("INSERT INTO sessions"):
                sessions.append(args["values"][0])
            if command == "rpc_to_sidecar":
                params = json.loads(args["line"]).get("params", {})
                if params.get("type") == "query":
                    queries.append(params)
    if mode == "reorder":
        if len(sessions) != 3 or len(set(sessions)) != 3 or len(queries) != 1:
            raise ValueError("Expected three original chats and one provider query")
        query = queries[0]
        if (query["id"] != sessions[-1] or query["agentType"] != "codex"
                or query["options"]["model"] != "gpt-5.6-terra" or query["prompt"] != REORDER_PROMPT):
            raise ValueError("The new tab did not send the fixture prompt on Terra")
        return
    edit = LOADOUT_EDITS.get(mode)
    if edit:
        verify_edited_favorite(rows, edit)
    if mode in ("remove", "replace-agent", "share"):
        if len(set(sessions)) != 2 or len(sessions) != 2 or queries:
            raise ValueError("The loadout change must preserve both original chats without a provider query")
        if mode == "remove":
            verify_removed_favorites(rows)
        return
    expected = LOADOUT_SHORTCUT_TURNS if mode == "shortcut" else [
        {"model": edit["model"] if edit else "gpt-5.6-terra",
         "prompt": LOADOUT_DRAFT if edit else "Send the two synthetic stream segments."},
    ]
    if len(sessions) != 2 or len(set(sessions)) != 2 or len(queries) != len(expected):
        raise ValueError("Unexpected number of original chats or provider queries")
    targets = {query["id"] for query in queries}
    if len(targets) != 1 or not targets.issubset(sessions):
        raise ValueError("The provider queries must use the same original chat")
    for query, turn in zip(queries, expected):
        if (query["agentType"] != "codex" or query["options"]["model"] != turn["model"]
                or turn["prompt"] not in query["prompt"]):
            raise ValueError("The original chat did not request the selected model and fixture prompt")
        if edit:
            opts = query["options"]
            agent = opts["agentParams"]
            if agent["modelReasoningEffort"] != edit["thinkingLevel"] or (
                    opts.get("fastMode", agent.get("fastMode", False)) != edit["fastMode"]):
                raise ValueError("The stock query did not carry the saved effort and Fast settings")


def verify_edited_favorite(rows, configuration):
    writes = []
    for row in rows:
        pending = {}
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "plugin:sql|execute":
                query, values = (payload["args"][key] for key in ("query", "values"))
                if query.startswith("INSERT INTO favorite_models"):
                    raise ValueError("Editing a favorite must preserve its ID")
                if query.startswith("UPDATE favorite_models") and values[-1] == TERRA_FAVORITE:
                    pending[step["rid"]] = json.loads(values[1])
            if (step["dir"] == "s2c" and payload.get("type") == "response"
                    and payload.get("ok") is True and step.get("rid") in pending):
                writes.append(pending.pop(step["rid"]))
    if not writes or any(writes[-1].get(key) != value for key, value in configuration.items()):
        raise ValueError("Expected the saved configuration on the original secondary favorite")


def verify_removed_favorites(rows):
    saves, additions = [], []
    for row in rows:
        pending = {}
        for step in row.get("steps", []):
            payload = step.get("payload")
            if not isinstance(payload, dict):
                continue
            if step["dir"] == "c2s" and payload.get("cmd") == "plugin:sql|execute":
                query, values = (payload["args"][key] for key in ("query", "values"))
                if query.startswith("DELETE FROM favorite_models") and "id NOT IN" in query:
                    pending[step["rid"]] = (saves, values[2:])
                if query.startswith("INSERT INTO favorite_models") and json.loads(values[4])["model"] == "gpt-5.6-terra":
                    pending[step["rid"]] = (additions, values[2])
            if (step["dir"] == "s2c" and payload.get("type") == "response"
                    and payload.get("ok") is True and step.get("rid") in pending):
                receipts, value = pending.pop(step["rid"])
                receipts.append(value)
    if len(additions) != 1 or additions[0] in (SOL_FAVORITE, TERRA_FAVORITE):
        raise ValueError("Expected one new Terra favorite between the two removals")
    if saves != [[SOL_FAVORITE], [SOL_FAVORITE, additions[0]], [SOL_FAVORITE]]:
        raise ValueError("Expected delete, add and drag-to-remove favorite changes in order")
