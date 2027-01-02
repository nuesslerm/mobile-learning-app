"""Verify Codex decisions or a stream reconnect against the isolated Conductor fixture."""
from contextlib import closing
import importlib.util
from pathlib import Path
import shutil
import sqlite3
import sys

import decision_proof
import reconnect_turn


HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parent


def verify_decision_tabs(database, state, provider_turns, chat_count):
    with closing(sqlite3.connect(database)) as db:
        active, = (value for value, in db.execute(
            "SELECT active_session_id FROM workspaces WHERE active_session_id IS NOT NULL"
        ))
        chats = {chat for chat, in db.execute(
            "SELECT id FROM sessions WHERE NOT is_hidden AND closed_at IS NULL"
        )}
    with closing(sqlite3.connect(state)) as db:
        counts = dict(db.execute("SELECT kind, count(*) FROM commands GROUP BY kind"))
    assert counts == {"workspace": 1, "chat": chat_count, "turn": provider_turns, "approval-reply": 2, "input-reply": 1}, counts
    assert len(chats) == chat_count and active in chats
    return active, chats


def main():
    args = sys.argv[1:]
    if len(args) < 2 or args[0] not in ("decisions", "reconnect") or args[1] not in ("pair", "mapper"):
        raise SystemExit("Use run.py <decisions|reconnect> <pair|mapper> with the fixture runner arguments")
    scenario, mode, *args = args
    target = FIXTURES / {"pair": "chat-window-replay.py", "mapper": "chat-window-mapper.py"}[mode]
    sys.argv = [str(target), *args, "--agent-retry", "codex", "--transparent"]
    sys.path.insert(0, str(FIXTURES))
    spec = importlib.util.spec_from_file_location("desktop", target)
    desktop = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(desktop)
    original = desktop.run_fixture

    def run_fixture(command, **options):
        command = command.copy()
        index = next(i for i, value in enumerate(command) if str(value) == str(FIXTURES / "codex-retry.lua"))
        profile = Path(command[index - 1])
        agent = profile.parent / "agent" if mode == "mapper" else profile / "native/fixture-agent"
        reopened = mode == "mapper" and options["env"].get("WF_CONDUCTOR_FIXTURE_RETRY_REOPEN") == "1"
        offline = command[index - 2] == "replay"
        if not reopened and not offline:
            shutil.copy2(FIXTURES / "queue-resume-agent/codex", agent)
            provider = "decision_server.py" if scenario == "decisions" else "reconnect_turn.py"
            shutil.copy2(HERE / provider, agent)
        journey = f"{scenario}-reopened.lua" if reopened else f"{scenario}.lua"
        command[index] = str(HERE / journey)
        report = Path(command[command.index("--out") + 1])
        relay_proof = None
        if scenario == "decisions" and offline:
            command.extend(["--settle-ms", "0"])
        if scenario == "reconnect":
            if mode == "mapper":
                options["env"] = {**options["env"], "WF_CONDUCTOR_FIXTURE_MAP_OUTAGE_ITEM": "1"}
            if not reopened:
                binary = shutil.which("wf-mimic")
                if binary is None:
                    raise ValueError("Build wf-mimic and put it on PATH")
                launcher = FIXTURES.parents[3] / "mimic/cli/src/infrastructure/verbs/electron/launcher.py"
                relay_proof = report.with_name(report.name + "-relay.jsonl")
                command = [sys.executable, HERE / "transparent_launch.py", binary, launcher,
                           relay_proof, "" if offline else agent, *command[index - 3:]]
        try:
            result = original(command, **options)
            if result.returncode == 0 and relay_proof is not None:
                reconnect_turn.verify_relay(relay_proof)
            return result
        finally:
            for name in ("fixture-error.log", "turns.jsonl"):
                proof = agent / name
                if proof.is_file():
                    shutil.copy2(proof, report.with_name(report.name + "-provider-" + name))

    def verify_provider(agent, _, *, offline=False, mapped=False):
        if scenario == "decisions":
            return decision_proof.verify_provider(agent, offline=offline)
        turns = agent / "turns.jsonl"
        if offline:
            if turns.exists():
                raise ValueError("Offline reconnect started the provider")
        else:
            reconnect_turn.verify_provider(turns)

    desktop.run_fixture = run_fixture
    desktop.agent_retry_fixture.verify_provider = verify_provider
    desktop.agent_retry_fixture.PROVIDER_TURNS = len(decision_proof.CASES) if scenario == "decisions" else 1
    if scenario == "decisions":
        desktop.agent_retry_fixture.verify_wire = lambda cassette, _, **kwargs: decision_proof.verify_wire(cassette, **kwargs)
        if mode == "mapper":
            desktop.open_tab_state = verify_decision_tabs
    else:
        desktop.agent_retry_fixture.verify_wire = lambda cassette, _, **kwargs: reconnect_turn.verify_wire(
            cassette, mapped=mode == "mapper", **kwargs,
        )
    desktop.main()


if __name__ == "__main__":
    main()
