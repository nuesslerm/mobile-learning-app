#!/usr/bin/env python3
"""One real agent CLI through rca-service and rca-exec: installs the pinned CLI (checked against tooling/mimic-drivers/provision/real-agents-pin.json), reads its one credential
from the vault in memory, and runs that backend's ignored flow test (backend/remote-chat-agent/service/tests/flow/real_backends.rs) with the credential in the environment of
that test alone. The report is the test's verdict with every credential value scrubbed.

Each run writes {leg, ok, ...} to REAL_BACKEND_OUT: the test's stable result (methods answered, final_state, never the reply; the test writes it to RCA_REAL_RESULT_OUT)
merged with the exit code and version, or {leg, ok: false, missing_key} when the vault holds no value for the leg's credential.

Usage: run_leg.py --leg claude|codex|opencode
       run_leg.py --install claude|codex|opencode --into <fresh dir>   (only the pinned, hash-checked CLI: prints the directory to put on PATH)
"""
import hashlib, json, os, re, subprocess, sys, tempfile, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
PINS = json.load(open(os.path.join(ROOT, "tooling", "mimic-drivers", "provision", "real-agents-pin.json")))
LEGS = {
    "claude": {"key": "CLAUDE_CODE_OAUTH_TOKEN", "env": "CLAUDE_CODE_OAUTH_TOKEN", "test": "given_the_pinned_claude_when_a_turn_writes_a_file"},
    "opencode": {"key": "OPENCODE_GO_API_KEY", "env": "OPENCODE_API_KEY", "test": "given_the_pinned_opencode_when_a_turn_writes_a_file"},
    "codex": {"key": "CODEX_OAUTH_JSON_B64", "env": "CODEX_OAUTH_JSON_B64", "test": "given_the_pinned_codex_when_a_turn_writes_a_file"},
}


def read_json(path):
    with open(path) as f:
        return json.load(f)


def write_out(record):
    out = os.environ.get("REAL_BACKEND_OUT")
    if out:
        with open(out, "w") as f:
            f.write(json.dumps(record, indent=2, sort_keys=True))


def fail(message, **extra):
    write_out(dict({"leg": LEG[0], "ok": False, "leg_error": message}, **extra))
    raise SystemExit(json.dumps({"ok": False, "leg_error": message}))


LEG = [None]


def vault(key):
    out = subprocess.run(["wf", "secret", "get", key, "--backend", "bitwarden"], capture_output=True, text=True, timeout=120)
    raw = out.stdout.strip()
    if out.returncode != 0 or not raw:
        fail(f"the vault has no value for {key}", missing_key=key)
    try:
        d = json.loads(raw)
        raw = d.get("value") or d.get("secret") or raw
    except Exception:
        pass
    return raw


def install(leg, work):
    pin = PINS[leg]
    platform = pin["platforms"]["linux-x64"]
    url = platform.get("url") or f"{pin['release']}/opencode-linux-x64.tar.gz"
    data = urllib.request.urlopen(url, timeout=600).read()
    if hashlib.sha256(data).hexdigest() != platform["sha256"]:
        fail(f"{leg} does not hash to its pin")
    os.makedirs(work, exist_ok=True)
    archive = os.path.join(work, leg + ".tgz")
    open(archive, "wb").write(data)
    subprocess.run(["tar", "xzf", archive, "-C", work], check=True)
    binary = os.path.join(work, platform.get("bin", leg))
    bindir = os.path.join(work, "bin")
    os.makedirs(bindir)
    os.chmod(binary, 0o755)
    os.symlink(binary, os.path.join(bindir, leg))
    return bindir


def scrub(text, secrets):
    for s in secrets:
        if s and len(s) >= 8:
            text = text.replace(s, "<secret>")
    return text


def main():
    if "--install" in sys.argv:
        leg = sys.argv[sys.argv.index("--install") + 1]
        LEG[0] = leg
        print(install(leg, sys.argv[sys.argv.index("--into") + 1]))
        return
    leg = sys.argv[sys.argv.index("--leg") + 1]
    LEG[0] = leg
    spec = LEGS[leg]
    secret = vault(spec["key"])
    work = tempfile.mkdtemp(prefix="real-backend-")
    bindir = install(leg, work)
    result_path = os.path.join(work, "result.json")
    env = dict(os.environ, RCA_REAL_RESULT_OUT=result_path, RCA_REAL_CLI_DIR=bindir, RCA_REAL_CREDENTIAL_ENV="" if leg == "codex" else spec["env"])
    env[spec["env"]] = secret
    login_out = os.path.join(work, "codex-auth.json")
    if leg == "codex":
        env["RCA_REAL_CODEX_AUTH_OUT"] = login_out
    cmd = ["cargo", "test", "--locked", "-p", "rca-service", "--test", "flow", spec["test"], "--", "--ignored", "--nocapture", "--test-threads=1"]
    run = subprocess.run(cmd, cwd=os.path.join(ROOT, "backend", "remote-chat-agent"), env=env, capture_output=True, text=True, timeout=3000)
    tail = scrub(re.sub(r"\x1b\[[0-9;]*m", "", run.stdout[-6000:] + "\n" + run.stderr[-6000:]), [secret])
    print(tail[-8000:])
    # the CLI refreshed the login it was given, which spends the refresh token: the new one goes back to the vault, or the next run starts with a used token
    if leg == "codex" and os.path.isfile(login_out):
        back = subprocess.run(["wf", "secret", "rotate-login", "codex", "--from", login_out], capture_output=True, text=True, timeout=120)
        print(f"rotate-login codex: exit {back.returncode} {scrub(back.stderr[-300:], [secret]).strip()}")
        os.remove(login_out)
    record = {"leg": leg, "ok": run.returncode == 0, "exit": run.returncode, "version": PINS[leg]["version"]}
    if os.path.isfile(result_path):
        try:
            record.update({k: v for k, v in read_json(result_path).items() if k in ("methods", "final_state", "replied", "wrote_file", "driver")})
        except ValueError:
            record["result_error"] = "the test wrote an unreadable result"
    write_out(record)
    sys.exit(run.returncode)


if __name__ == "__main__":
    main()
