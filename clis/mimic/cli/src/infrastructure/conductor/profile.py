import json
import re
from pathlib import Path

NAME = "Conductor"
SCHEMA = "mimic-conductor/1"
APP = Path("/Applications/Conductor.app")
PREPARE_PAGE = "conductor-prepare"
SLOT = "conductor-fixture"
CDP_PAGE = "tauri://localhost/"
BINARY = "MacOS/Conductor"
BRIDGE = "Resources/wf-conductor-native"
ENV = "WF_CONDUCTOR"
SESSION_PREFIX = "wfc-"
MASK = "/fixture/conductor"
VERSION = "0.101.2"
PIN = {
    "MacOS/Conductor": "de8d19b376fede288de177b8d6706ef440ca3280da1e5bab3a7f230d2cc8cf54",
    "Resources/app.asar": "c81e18fada87a59ad94564a6e331a94300fb32025818560ed9e5b943077a2f1f",
    "Resources/conductor-native-server": "cc7a9398cae89e819fda7485276b8e0c3382d2285460169790721d64558e56f7",
}
BUNDLE = "Conductor Fixture.app/Contents"
CDP_PROFILE = "renderer/Library/Application Support/com.conductor.app/electron"


def environment(root, session, mode):
    return {
        "WF_CONDUCTOR_PROFILE_ROOT": str(root / "renderer"),
        "WF_CONDUCTOR_NATIVE_ROOT": str(root / "native"),
        "WF_CONDUCTOR_SESSION": str(session),
        "WF_CONDUCTOR_MODE": mode,
        "CONDUCTOR_ISOLATED_TEST_MODE": "1",
        "CONDUCTOR_HONEYCOMB_LOGS_DISABLED": "true",
    }


def startup_arguments(link):
    if link is None:
        return []
    uuid = r"[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}"
    if not re.fullmatch(rf"conductor://workspace[?]id={uuid}&session={uuid}", link):
        raise ValueError("Use a Conductor workspace chat link")
    return [link]


def validate_account(root, account_port, mode):
    if account_port is None or mode == "replay":
        return
    secrets_path = root / "native/secrets.json"
    settings = json.loads(secrets_path.read_text()) if secrets_path.is_file() else {}
    token = settings.get("conductor_api_token") if isinstance(settings, dict) else None
    if not isinstance(token, str) or not token.startswith("fx-"):
        raise ValueError("--account-listener requires a synthetic fx- account token in the fixture")
