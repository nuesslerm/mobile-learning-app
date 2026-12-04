"""Seed and serve synthetic model favorites for the desktop fixture."""

import contextlib
import json
import sqlite3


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
