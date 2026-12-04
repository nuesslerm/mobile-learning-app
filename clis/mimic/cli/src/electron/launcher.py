import argparse
import fcntl
import hashlib
import json
import os
import plistlib
import re
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import urllib.request
from contextlib import ExitStack, contextmanager
from pathlib import Path
from types import ModuleType

WF, MIMIC, PROFILE_SOURCE, PATCH_SOURCE, OFFSCREEN_SOURCE, NATIVE_BRIDGE = sys.argv[1:7]
profile = ModuleType("electron_profile")
exec(compile(PROFILE_SOURCE, "profile.py", "exec"), profile.__dict__)
PF_LEASE_SOURCE = os.environ.pop("WF_MIMIC_PF_LEASE_SOURCE", None)
ASAR = ["pnpm", "--package=@electron/asar@4.3.4", "dlx", "asar"]


def sha256(file):
    with file.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def archive_header(file):
    with file.open("rb") as source:
        size_tag, header_size = struct.unpack("<II", source.read(8))
        if size_tag != 4 or not 8 <= header_size <= 4 * 1024 * 1024:
            raise ValueError("Unexpected ASAR header size")
        data = source.read(header_size)
        _, length = struct.unpack_from("<II", data)
        if not 0 < length <= len(data) - 8:
            raise ValueError("Unexpected ASAR header length")
        return hashlib.sha256(data[8:8 + length]).hexdigest()


def check_pin(app):
    with (app / "Contents/Info.plist").open("rb") as file:
        if plistlib.load(file).get("CFBundleShortVersionString") != profile.VERSION:
            raise ValueError(f"{profile.NAME} {profile.VERSION} is required")
    for relative, expected in profile.PIN.items():
        if sha256(app / "Contents" / relative) != expected:
            raise ValueError(f"{profile.NAME} {profile.VERSION} hash changed for {relative}")
    checked(["codesign", "--verify", "--deep", "--strict", app])


def checked(args, **kwargs):
    subprocess.run(args, check=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                   stderr=subprocess.DEVNULL, **kwargs)


def prepare(args):
    check_pin(args.app)
    root = args.root.resolve()
    root.mkdir(mode=0o700)
    dest = root / profile.BUNDLE
    checked(["ditto", args.app, dest.parent])
    with tempfile.TemporaryDirectory(dir=root) as work:
        source = Path(work) / "app"
        archive = dest / "Resources/app.asar"
        checked([*ASAR, "extract", archive, source], cwd=work)
        patch = Path(work) / "patch.cjs"
        patch.write_text(PATCH_SOURCE)
        patch.with_name("offscreen-errors.cjs").write_text(OFFSCREEN_SOURCE)
        checked(["node", patch, source], cwd=work)
        checked([*ASAR, "pack", source, archive], cwd=work)
    info = dest / "Info.plist"
    settings = plistlib.loads(info.read_bytes())
    settings.pop("CFBundleURLTypes", None)
    settings["ElectronAsarIntegrity"]["Resources/app.asar"]["hash"] = archive_header(archive)
    info.write_bytes(plistlib.dumps(settings))
    bridge = dest / profile.BRIDGE
    bridge.write_text(NATIVE_BRIDGE)
    bridge.chmod(0o700)
    checked(["codesign", "--deep", "--force", "--sign", "-", "--options", "0",
             "--preserve-metadata=entitlements", dest.parent])
    checked(["codesign", "--verify", "--deep", "--strict", dest.parent])
    (root / "renderer").mkdir()
    (root / "native").mkdir()
    (root / "fixture.json").write_text(json.dumps({"version": profile.VERSION, "pin": profile.PIN, "accountFixture": True,
                                                   "offscreenFixture": True, "offscreenFatalExit": True, "offscreenFocusGuard": True,
                                                   "agentFileDialogGuard": True}))
    return {"version": profile.VERSION, "fixture": str(root), "sha256": profile.PIN}


class Interrupted(Exception):
    pass


def interrupt(number, _frame):
    raise Interrupted(number)


def signal_group(group, signum):
    try:
        os.killpg(group, signum)
    except ProcessLookupError:
        return False
    return True


def wait_for_group_exit(child, timeout):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        child.poll()
        try:
            if not signal_group(child.pid, 0):
                return True
        except PermissionError:
            pass  # Darwin can return EPERM while the last killed helper is exiting.
        time.sleep(0.05)
    return False


def reap_group(child):
    try:
        signalled = signal_group(child.pid, signal.SIGTERM)
    except PermissionError:
        if not wait_for_group_exit(child, 4):
            raise
        signalled = False
    if signalled and not wait_for_group_exit(child, 4):
        signal_group(child.pid, signal.SIGKILL)
        if not wait_for_group_exit(child, 4):
            raise ValueError(f"Fixture process group {child.pid} did not exit after SIGKILL")
    child.wait(timeout=4)


@contextmanager
def process(args, env, stdout=subprocess.DEVNULL, graceful=False):
    child = subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL, stdout=stdout,
                             stderr=subprocess.DEVNULL, start_new_session=True)
    try:
        yield child
    finally:
        requested_shutdown = graceful and child.poll() is None
        if requested_shutdown:
            child.terminate()
            try:
                child.wait(timeout=8)
            except subprocess.TimeoutExpired:
                pass
        reap_group(child)
    if graceful and child.returncode != 0 and not (requested_shutdown and child.returncode == -signal.SIGTERM):
        raise ValueError(f"{profile.NAME} fixture exited unexpectedly (exit {child.returncode})")


def wait_for(child, description, probe, timeout=35):
    deadline = time.monotonic() + timeout
    while child.poll() is None and time.monotonic() < deadline:
        try:
            value = probe()
            if value is not None:
                return value
        except (OSError, ValueError, KeyError, IndexError):
            pass
        time.sleep(0.1)
    raise ValueError(f"{description} did not become ready (exit {child.poll()})")


def port_number(listener):
    match = re.fullmatch(r"127\.0\.0\.1:(\d{1,5})", listener)
    if not match or not 1 <= int(match[1]) <= 65535:
        raise ValueError("Expected a listener at 127.0.0.1:<port>")
    return int(match[1])


def endpoint(port_file, opener):
    port = int(port_file.read_text().splitlines()[0])
    port_number(f"127.0.0.1:{port}")
    url = f"http://127.0.0.1:{port}"
    with opener.open(f"{url}/json/list", timeout=1) as response:
        for target in json.load(response):
            if target.get("type") == "page" and target["url"].startswith(profile.CDP_PAGE):
                return url
    return None


def prepare_renderer(app, daemon, cdp, expression, opener):
    def call(method, *, timeout=5, **args):
        body = json.dumps({"method": method, "args": {"name": profile.PREPARE_PAGE, **args}}).encode()
        request = urllib.request.Request(f"{daemon}/call", data=body,
                                         headers={"Content-Type": "application/json"})
        with opener.open(request, timeout=timeout) as response:
            reply = json.load(response)
        if not reply.get("ok"):
            raise ValueError(f"Renderer preparation failed during {method}")
        return reply["result"]

    try:
        call("open", timeout=35, cdpEndpoint=cdp, requireLoopback=True)
    except TimeoutError as error:
        raise ValueError("Renderer CDP attach did not answer within 35 seconds") from error
    wait_for(app, "Renderer preparation", lambda:
             True if call("eval", expression=expression).get("result") == "true" else None)


def browser_journey(app, port_file, session, script, output, publish, env, prepare_js, journey_driver, replay, transport=None):
    with ExitStack() as stack:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        cdp = wait_for(app, f"{profile.NAME} renderer", lambda: endpoint(port_file, opener))
        daemon = stack.enter_context(process([WF, "browser-daemon", "--port", "0",
                                               "--screenshot-dir", session / "shots"], env))
        url = wait_for(daemon, "Browser harness", lambda:
                 json.loads((session / "registry.json").read_text())["slots"][profile.SLOT]["browserMcp"]["url"])
        if prepare_js is not None:
            prepare_renderer(app, url, cdp, prepare_js, opener)
        command = [WF, "browser", "test", script, "--cdp-endpoint", cdp, "--test-output-dir", output]
        driver_env = {**env, "WF_BROWSER_NO_START": "1"}
        if journey_driver:
            trace = session / "recording.trace.jsonl"
            if trace.is_file():
                driver_env["WF_MIMIC_RECORD_TRACE"] = str(trace)
            if "WF_JOURNEY_PLANNER" in os.environ:
                driver_env["WF_JOURNEY_PLANNER"] = os.environ["WF_JOURNEY_PLANNER"]
            command = [journey_driver, "--task", script, "--daemon-url", url, "--cdp-endpoint", cdp, "--out", output]
        elif publish:
            command.append("--publish")
        test = stack.enter_context(process(command, driver_env, stdout=subprocess.PIPE))
        while True:
            try:
                stdout, _ = test.communicate(timeout=0.25)
                break
            except subprocess.TimeoutExpired as error:
                if transport is not None:
                    transport.check()
                if replay is not None and replay.poll() is not None:
                    return cdp, 2, None
                if app.poll() is not None:
                    raise ValueError(f"{profile.NAME} fixture exited during the browser journey (exit {app.returncode})") from error
        bundle = next((line.removeprefix("bundle: ") for line in reversed(stdout.decode(errors="replace").splitlines())
                       if line.startswith("bundle: ")), None) if publish else None
        return cdp, test.returncode, bundle


def transparent_lease(stack):
    module = ModuleType("mimic_pf_lease")
    exec(compile(PF_LEASE_SOURCE, "pf_lease.py", "exec"), module.__dict__)
    return stack.enter_context(module.lease(PF_LEASE_SOURCE))


def start_recorder(app, stack, env, session, record_set, masks, trace_live, transport=None):
    port = wait_for(app, f"{profile.NAME} native server", lambda: int((session / "native-port").read_text()))
    ready = session / "record-ready"
    command = [MIMIC, "mimic", "proxy", "record", "--set", record_set, "--mask", masks,
               "--upstream", f"http://127.0.0.1:{port}", "--listen", "127.0.0.1:0", "--ready", ready]
    if transport is not None:
        command.extend(["--upstream-source", transport.source])
    if trace_live:
        command.extend(["--trace", session / "recording.trace.jsonl"])
    child = stack.enter_context(process(command, env, stdout=subprocess.PIPE))
    listener = wait_for(child, "Mimic recorder", lambda: json.loads(ready.read_text())["listen"])
    target = port_number(listener)
    if transport is not None:
        transport.redirect(port, target)
    (session / "record-port").write_text(str(port if transport is not None else target))
    return listener, child


def proxy_result(child):
    if child.poll() is None:
        child.terminate()
    stdout, _ = child.communicate(timeout=15)
    return json.loads(stdout)



def replay_mismatch_event(mismatch):
    event = {"protocol": mismatch["protocol"], "reason": mismatch["reason"]}
    if mismatch.get("connection") and re.fullmatch(r"[a-zA-Z_][a-zA-Z0-9_.:|-]*", mismatch["what"]):
        event["method"] = mismatch["what"]
    nearest = mismatch.get("nearest")
    if nearest:
        event["cassette"] = nearest["cassette"]
        if "step" in nearest:
            event["step"] = nearest["step"]
    return event


def run(args):
    if (args.mode == "replay") != (args.set is not None):
        raise ValueError("--set is required for replay")
    if args.settle_ms is not None and (args.mode != "replay" or args.settle_ms < 0):
        raise ValueError("--settle-ms requires replay mode and a nonnegative delay")
    if (args.mode == "mapper") != (args.listener is not None):
        raise ValueError("--listener is required for mapper")
    if args.transparent and (not PF_LEASE_SOURCE or (args.mode == "reference" and not args.record_set)):
        raise ValueError("--transparent requires a recording, replay or mapper run")
    if args.record_set and args.mode != "reference":
        raise ValueError("--record-set requires reference mode")
    if args.reply_path and args.mode != "replay":
        raise ValueError("--reply-path requires replay mode")
    if args.mask and not (args.record_set or args.mode == "replay"):
        raise ValueError("--mask requires recording or replay mode")
    startup_args = profile.startup_arguments(args.startup_link)
    account_port = port_number(args.account_listener) if args.account_listener else None
    if args.journey_driver and args.publish:
        raise ValueError("Publish the journey driver report after its independent outcome check")
    root = args.root.resolve(strict=True)
    masks = f"{root}={profile.MASK}"
    if args.mask:
        masks += "," + args.mask
    if root.stat().st_uid != os.getuid() or root.stat().st_mode & 0o077:
        raise ValueError("Use a private fixture directory created by prepare")
    fixture = json.loads((root / "fixture.json").read_text())
    if not isinstance(fixture, dict) or fixture.get("version") != profile.VERSION or fixture.get("pin") != profile.PIN:
        raise ValueError("Run prepare for the pinned version")
    if args.journey_driver and fixture.get("agentFileDialogGuard") is not True:
        raise ValueError("Reprepare the fixture to disable native file dialogs during agent journeys")
    if args.offscreen and fixture.get("offscreenFixture") is not True:
        raise ValueError("Prepare the fixture with this launcher before using --offscreen")
    if args.offscreen and fixture.get("offscreenFatalExit") is not True:
        raise ValueError("Reprepare the fixture to enable non-interactive offscreen error handling")
    if args.offscreen and startup_args and fixture.get("offscreenFocusGuard") is not True:
        raise ValueError("Reprepare the fixture to keep startup links offscreen")
    if account_port is not None and fixture.get("accountFixture") is not True:
        raise ValueError("Prepare the fixture with this launcher before using --account-listener")
    profile.validate_account(root, account_port, args.mode)
    binary = root / profile.BUNDLE / profile.BINARY
    checked(["codesign", "--verify", "--deep", "--strict", binary.parents[2]])
    if args.record_set and (root / profile.BUNDLE / profile.BRIDGE).read_text() != NATIVE_BRIDGE:
        raise ValueError("Prepare the fixture with this launcher before recording")
    script = args.script.resolve(strict=True)
    prepare_js = args.prepare_js.read_text() if args.prepare_js else None
    output = args.out.resolve()
    if output.exists():
        raise ValueError("Use a new --out directory for each run")
    with (root / "fixture.lock").open("a") as lock, ExitStack() as stack:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        session = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix=profile.SESSION_PREFIX, dir="/tmp")))
        env = {**os.environ, "WF_BROWSER_SLOT": profile.SLOT, "WF_REGISTRY_DIR": str(session),
               "TMPDIR": str(session), **profile.environment(root, session, args.mode)}
        env.pop("WF_JOURNEY_PLANNER", None)
        dialog_guard = f"{profile.ENV}_BLOCK_FILE_DIALOGS"
        env.pop(dialog_guard, None)
        if args.journey_driver:
            env[dialog_guard] = "1"
        offscreen_proof = session / "offscreen.json"
        offscreen_error = session / "offscreen-error"
        env.pop(f"{profile.ENV}_OFFSCREEN_PROOF", None)
        env.pop(f"{profile.ENV}_OFFSCREEN_ERROR", None)
        if args.offscreen:
            env[f"{profile.ENV}_OFFSCREEN_PROOF"] = str(offscreen_proof)
            env[f"{profile.ENV}_OFFSCREEN_ERROR"] = str(offscreen_error)
        env.pop(f"{profile.ENV}_ACCOUNT_ORIGIN", None)
        if account_port is not None:
            env[f"{profile.ENV}_ACCOUNT_ORIGIN"] = f"http://127.0.0.1:{account_port}"
        if args.publish:
            env.setdefault("WF_TEST_RUNS_DIR", str(output.with_name(output.name + "-bundles")))
            env.setdefault("WF_SITE", profile.SLOT)
        transport = transparent_lease(stack) if args.transparent else None
        app_port = None
        listener = args.listener
        replay = None
        if args.mode == "replay":
            cassette = args.set.resolve(strict=True)
            ready = session / "replay-ready"
            command = [MIMIC, "mimic", "proxy", "replay", cassette, "--listen", "127.0.0.1:0",
                       "--ready", ready, "--fail-fast", "--mask", masks]
            if args.reply_path:
                command.extend(["--reply-path", args.reply_path])
            if args.settle_ms is not None:
                command.extend(["--settle-ms", str(args.settle_ms)])
            replay = stack.enter_context(process(command, env, stdout=subprocess.PIPE))
            listener = wait_for(replay, "Mimic replay", lambda: json.loads(ready.read_text())["listen"])
        if listener is not None:
            port = port_number(listener)
            app_port = port
            if transport is not None:
                reservation = stack.enter_context(socket.socket())
                reservation.bind(("127.0.0.1", 0))
                app_port = reservation.getsockname()[1]
                transport.redirect(app_port, port)
            env[f"{profile.ENV}_PORT"] = str(app_port)

        recorder = None
        if args.record_set:
            env[f"{profile.ENV}_RECORD"] = "1"
        else:
            env.pop(f"{profile.ENV}_RECORD", None)
        port_file = root / profile.CDP_PROFILE / "DevToolsActivePort"
        port_file.unlink(missing_ok=True)
        launch = [binary, "--remote-debugging-address=127.0.0.1", "--remote-debugging-port=0", "--use-mock-keychain"]
        if args.offscreen:
            launch.append("--disable-gpu-shader-disk-cache")
        launch.extend(startup_args)
        try:
            with process(launch, env, graceful=True) as app:
                if args.record_set:
                    listener, recorder = start_recorder(app, stack, env, session, args.record_set.resolve(), masks, bool(args.journey_driver), transport)
                cdp, status, bundle = browser_journey(app, port_file, session, script, output,
                                                     args.publish, env, prepare_js, args.journey_driver, replay, transport)
        except (OSError, ValueError):
            if not offscreen_error.is_file():
                raise
        if transport is not None:
            transport.check()
        fixture_error = offscreen_error.read_text() if offscreen_error.is_file() else None
        replay_summary = proxy_result(replay) if replay is not None and replay.poll() is not None else None
        if fixture_error and not (replay_summary and replay_summary.get("mismatch_count")):
            raise ValueError(fixture_error)
        if fixture_error:
            cdp, status, bundle = None, 2, None
        valid = (output / "report.json").is_file()
        native = session / "native-port"
        result = {"mode": args.mode, "cdpEndpoint": cdp, "proxyListener": listener,
                  "nativePort": int(native.read_text()) if native.is_file() else None,
                  "report": str(output / "report.json") if valid else None, "exit": status}
        if transport is not None:
            result["transparent"] = {
                "appEndpoint": f"127.0.0.1:{result['nativePort'] if app_port is None else app_port}",
                "proxyEndpoint": listener,
            }
        if account_port is not None:
            result["accountListener"] = args.account_listener
        if not valid:
            result["error"] = "Browser harness did not produce a report"
        if args.offscreen:
            proof = json.loads(offscreen_proof.read_text()) if offscreen_proof.is_file() else {}
            result["offscreen"] = proof
            if proof.get("windowVisible") is not False or proof.get("offscreen") is not True:
                result["error"] = f"The hidden {profile.NAME} renderer did not report an offscreen frame"
        if args.publish:
            result["bundle"] = bundle
            if bundle is None or not Path(bundle).is_file():
                result["error"] = "Browser harness did not publish a bundle"
        if recorder is not None:
            summary = proxy_result(recorder)
            result["recorded"] = {"ok": summary.get("ok", False), "interactions": summary.get("interactions", 0),
                                  "failures": summary.get("failures", [])}
            trace = session / "recording.trace.jsonl"
            if trace.is_file() and valid:
                shutil.copyfile(trace, output / trace.name)
                result["recorded"]["trace"] = trace.name
            if recorder.returncode != 0 or not summary.get("ok"):
                result["error"] = summary.get("error", "Mimic recording failed")
        if replay is not None:
            summary = replay_summary if replay_summary is not None else proxy_result(replay)
            if fixture_error:
                result["fixtureError"] = fixture_error
            if "mismatch_count" not in summary:
                result["error"] = "Mimic replay did not produce a summary"
            else:
                result["replay"] = {"mismatchCount": summary["mismatch_count"],
                                    "upstreamConnections": summary["upstream_connections"]}
                if replay.returncode != 0 or not summary["ok"]:
                    result["error"] = "Mimic replay reported a mismatch"
                    mismatches = summary.get("mismatches", [])
                    if mismatches:
                        result["replay"]["mismatchEvents"] = [replay_mismatch_event(m) for m in mismatches]
                        first = mismatches[0]
                        diffs = (first.get("nearest") or {}).get("diff", [])
                        result["replay"]["firstMismatch"] = {
                            "what": first["what"], "reason": first["reason"],
                            "paths": [diff["path"] for diff in diffs],
                        }
        return result


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="verb", required=True)
    setup = sub.add_parser("prepare")
    setup.add_argument("root", type=Path)
    setup.add_argument("--app", type=Path, default=profile.APP)
    journey = sub.add_parser("run")
    journey.add_argument("mode", choices=["reference", "replay", "mapper"])
    journey.add_argument("root", type=Path)
    journey.add_argument("script", type=Path)
    journey.add_argument("--journey-driver", type=Path)
    journey.add_argument("--out", type=Path, required=True)
    journey.add_argument("--set", type=Path)
    journey.add_argument("--listener")
    journey.add_argument("--account-listener")
    journey.add_argument("--prepare-js", type=Path)
    journey.add_argument("--record-set", type=Path)
    journey.add_argument("--mask")
    journey.add_argument("--reply-path")
    journey.add_argument("--settle-ms", type=int)
    journey.add_argument("--startup-link")
    journey.add_argument("--publish", action="store_true")
    journey.add_argument("--offscreen", action="store_true")
    journey.add_argument("--transparent", action="store_true")
    args = parser.parse_args(sys.argv[7:])
    os.umask(0o077)
    signal.signal(signal.SIGTERM, interrupt)
    signal.signal(signal.SIGINT, interrupt)
    try:
        if sys.platform != "darwin":
            raise ValueError(f"{profile.NAME} Desktop fixtures require macOS")
        result = prepare(args) if args.verb == "prepare" else run(args)
        exit_code = result.get("exit", 0)
        if "error" in result:
            exit_code = exit_code or 2
    except Interrupted as error:
        result, exit_code = {"error": f"{profile.NAME} fixture interrupted"}, 128 + error.args[0]
    except subprocess.CalledProcessError as error:
        result, exit_code = {"error": f"{Path(error.cmd[0]).name} exited {error.returncode}"}, 2
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        result, exit_code = {"error": str(error)}, 2
    print(json.dumps({"schema": profile.SCHEMA, "ok": exit_code == 0, **result}))
    return exit_code if exit_code >= 0 else 1


if __name__ == "__main__":
    sys.exit(main())
