import argparse
import fcntl
import hashlib
import json
import os
import plistlib
import re
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time
import urllib.request
from contextlib import ExitStack, contextmanager
from pathlib import Path

WF, MIMIC, NATIVE_BRIDGE = sys.argv[1:4]
VERSION = "0.101.2"
PIN = {
    "MacOS/Conductor": "de8d19b376fede288de177b8d6706ef440ca3280da1e5bab3a7f230d2cc8cf54",
    "Resources/app.asar": "c81e18fada87a59ad94564a6e331a94300fb32025818560ed9e5b943077a2f1f",
    "Resources/conductor-native-server": "cc7a9398cae89e819fda7485276b8e0c3382d2285460169790721d64558e56f7",
}
ASAR = ["pnpm", "--package=@electron/asar@4.3.4", "dlx", "asar"]
BUNDLE = "Conductor Fixture.app/Contents"
PROFILE = "renderer/Library/Application Support/com.conductor.app/electron"
REPLACEMENTS = {
    "const home = import_node_os3.default.homedir();":
        'const home = process.env.WF_CONDUCTOR_PROFILE_ROOT;\n'
        '  if (!home || !import_node_path5.default.isAbsolute(home)) throw new Error("Missing fixture profile");',
    "      ...restored === void 0 ? {} : { center: false },":
        '      ...restored === void 0 ? {} : { center: false },\n'
        '      ...process.env.WF_CONDUCTOR_OFFSCREEN_PROOF ? { show: false } : {},',
    "        preload: withPreload ? this.options.preloadPath : void 0,":
        '        preload: withPreload ? this.options.preloadPath : void 0,\n'
        '        ...process.env.WF_CONDUCTOR_OFFSCREEN_PROOF ? { offscreen: true, backgroundThrottling: false } : {},',
    '    window2.once("ready-to-show", () => window2.show());':
        '    const offscreenProof = process.env.WF_CONDUCTOR_OFFSCREEN_PROOF;\n'
        '    if (offscreenProof) {\n'
        '      window2.webContents.once("paint", (_event, _dirty, image) => {\n'
        '        require("node:fs").writeFileSync(offscreenProof, JSON.stringify({\n'
        '          windowVisible: window2.isVisible(), bitmap: image.getSize(), offscreen: window2.webContents.isOffscreen()\n'
        '        }));\n'
        '      });\n'
        '    } else {\n'
        '      window2.once("ready-to-show", () => window2.show());\n'
        '    }',
    "    if (restored?.maximized === true) {":
        "    if (!process.env.WF_CONDUCTOR_OFFSCREEN_PROOF && restored?.maximized === true) {",
    "    if (restored?.fullscreen === true) {":
        "    if (!process.env.WF_CONDUCTOR_OFFSCREEN_PROOF && restored?.fullscreen === true) {",
    "window2.loadURL(url2.toString())":
        'if (process.env.WF_CONDUCTOR_ACCOUNT_ORIGIN) {\n'
        '      url2.searchParams.set("wfFixtureAccount", process.env.WF_CONDUCTOR_ACCOUNT_ORIGIN);\n'
        '    }\n'
        '    window2.loadURL(url2.toString())',
    "function registerDeepLinkScheme() {":
        "function registerDeepLinkScheme() {\n  if (isIsolatedTestMode()) return;",
    '"conductor-native-server");\n  }\n  return process.env.CONDUCTOR_NATIVE_SERVER_PATH':
        '"wf-conductor-native");\n  }\n  return process.env.CONDUCTOR_NATIVE_SERVER_PATH',
    "CONDUCTOR_APP_DATA_DIR: paths.appData,\n    CONDUCTOR_APP_CONFIG_DIR: paths.appConfig,\n    CONDUCTOR_APP_LOG_DIR: paths.appLog,":
        "CONDUCTOR_APP_DATA_DIR: process.env.WF_CONDUCTOR_NATIVE_ROOT,\n"
        "    CONDUCTOR_APP_CONFIG_DIR: process.env.WF_CONDUCTOR_NATIVE_ROOT,\n"
        "    CONDUCTOR_APP_LOG_DIR: process.env.WF_CONDUCTOR_NATIVE_ROOT,"
}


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
        if plistlib.load(file).get("CFBundleShortVersionString") != VERSION:
            raise ValueError(f"Conductor {VERSION} is required")
    for relative, expected in PIN.items():
        if sha256(app / "Contents" / relative) != expected:
            raise ValueError(f"Conductor {VERSION} hash changed for {relative}")
    checked(["codesign", "--verify", "--deep", "--strict", app])


def checked(args, **kwargs):
    subprocess.run(args, check=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                   stderr=subprocess.DEVNULL, **kwargs)


def prepare(args):
    check_pin(args.app)
    root = args.root.resolve()
    root.mkdir(mode=0o700)
    dest = root / BUNDLE
    checked(["ditto", args.app, dest.parent])
    with tempfile.TemporaryDirectory(dir=root) as work:
        source = Path(work) / "app"
        archive = dest / "Resources/app.asar"
        checked([*ASAR, "extract", archive, source], cwd=work)
        entry = source / "main.cjs"
        content = entry.read_text()
        for original, replacement in REPLACEMENTS.items():
            if content.count(original) != 1:
                raise ValueError("Pinned Conductor bootstrap does not match")
            content = content.replace(original, replacement)
        entry.write_text(content)
        renderers = list(source.rglob("main-NUpOzpAs.js"))
        if len(renderers) != 1:
            raise ValueError("Pinned Conductor renderer asset does not match")
        renderer = renderers[0]
        content = renderer.read_text()
        original = "conductorProxyUrl:V3,"
        if content.count(original) != 1:
            raise ValueError("Pinned Conductor account URL does not match")
        replacement = ('conductorProxyUrl:(/^http:\\/\\/127\\.0\\.0\\.1:\\d+$/.test('
                       'new URLSearchParams(location.search).get("wfFixtureAccount") ?? "")'
                       ' ? new URLSearchParams(location.search).get("wfFixtureAccount") : V3),')
        renderer.write_text(content.replace(original, replacement))
        checked([*ASAR, "pack", source, archive], cwd=work)
    info = dest / "Info.plist"
    settings = plistlib.loads(info.read_bytes())
    settings.pop("CFBundleURLTypes", None)
    settings["ElectronAsarIntegrity"]["Resources/app.asar"]["hash"] = archive_header(archive)
    info.write_bytes(plistlib.dumps(settings))
    bridge = dest / "Resources/wf-conductor-native"
    bridge.write_text(NATIVE_BRIDGE)
    bridge.chmod(0o700)
    checked(["codesign", "--deep", "--force", "--sign", "-", "--options", "0",
             "--preserve-metadata=entitlements", dest.parent])
    checked(["codesign", "--verify", "--deep", "--strict", dest.parent])
    (root / "renderer").mkdir()
    (root / "native").mkdir()
    (root / "fixture.json").write_text(json.dumps({"version": VERSION, "pin": PIN,
                                                   "accountFixture": True, "offscreenFixture": True}))
    return {"version": VERSION, "fixture": str(root), "sha256": PIN}


class Interrupted(Exception):
    pass


def interrupt(number, _frame):
    raise Interrupted(number)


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
        try:
            os.killpg(child.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            child.wait(timeout=4)
        except subprocess.TimeoutExpired:
            os.killpg(child.pid, signal.SIGKILL)
            child.wait()
    if graceful and child.returncode != 0 and not (requested_shutdown and child.returncode == -signal.SIGTERM):
        raise ValueError(f"Conductor fixture exited unexpectedly (exit {child.returncode})")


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
            if target.get("type") == "page" and target["url"].startswith("tauri://localhost/"):
                return url
    return None


def prepare_renderer(app, daemon, cdp, expression, opener):
    def call(method, *, timeout=5, **args):
        body = json.dumps({"method": method, "args": {"name": "conductor-prepare", **args}}).encode()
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


def browser_journey(app, port_file, session, script, output, publish, env, prepare_js):
    with ExitStack() as stack:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        cdp = wait_for(app, "Conductor renderer", lambda: endpoint(port_file, opener))
        daemon = stack.enter_context(process([WF, "browser-daemon", "--port", "0",
                                               "--screenshot-dir", session / "shots"], env))
        url = wait_for(daemon, "Browser harness", lambda:
                 json.loads((session / "registry.json").read_text())["slots"]["conductor-fixture"]["browserMcp"]["url"])
        if prepare_js is not None:
            prepare_renderer(app, url, cdp, prepare_js, opener)
        command = [WF, "browser", "test", script, "--cdp-endpoint", cdp, "--test-output-dir", output]
        if publish:
            command.append("--publish")
        test = stack.enter_context(process(command, {**env, "WF_BROWSER_NO_START": "1"}, stdout=subprocess.PIPE))
        stdout, _ = test.communicate()
        bundle = next((line.removeprefix("bundle: ") for line in reversed(stdout.decode(errors="replace").splitlines())
                       if line.startswith("bundle: ")), None) if publish else None
        return cdp, test.returncode, bundle


def start_recorder(app, stack, env, session, record_set, masks):
    port = wait_for(app, "Conductor native server", lambda: int((session / "native-port").read_text()))
    ready = session / "record-ready"
    child = stack.enter_context(process([
        MIMIC, "mimic", "proxy", "record", "--set", record_set, "--mask", masks,
        "--upstream", f"http://127.0.0.1:{port}", "--listen", "127.0.0.1:0", "--ready", ready
    ], env, stdout=subprocess.PIPE))
    listener = wait_for(child, "Mimic recorder", lambda: json.loads(ready.read_text())["listen"])
    (session / "record-port").write_text(str(port_number(listener)))
    return listener, child


def proxy_result(child):
    if child.poll() is None:
        child.terminate()
    stdout, _ = child.communicate(timeout=15)
    return json.loads(stdout)



def run(args):
    if (args.mode == "replay") != (args.set is not None):
        raise ValueError("--set is required for replay")
    if (args.mode == "mapper") != (args.listener is not None):
        raise ValueError("--listener is required for mapper")
    if args.record_set and args.mode != "reference":
        raise ValueError("--record-set requires reference mode")
    if args.reply_path and args.mode != "replay":
        raise ValueError("--reply-path requires replay mode")
    if args.mask and not (args.record_set or args.mode == "replay"):
        raise ValueError("--mask requires recording or replay mode")
    account_port = port_number(args.account_listener) if args.account_listener else None
    root = args.root.resolve(strict=True)
    masks = f"{root}=/fixture/conductor"
    if args.mask:
        masks += "," + args.mask
    if root.stat().st_uid != os.getuid() or root.stat().st_mode & 0o077:
        raise ValueError("Use a private fixture directory created by prepare")
    fixture = json.loads((root / "fixture.json").read_text())
    if not isinstance(fixture, dict) or fixture.get("version") != VERSION or fixture.get("pin") != PIN:
        raise ValueError("Run prepare for the pinned version")
    if args.offscreen and fixture.get("offscreenFixture") is not True:
        raise ValueError("Prepare the fixture with this launcher before using --offscreen")
    if account_port is not None and fixture.get("accountFixture") is not True:
        raise ValueError("Prepare the fixture with this launcher before using --account-listener")
    if account_port is not None and args.mode != "replay":
        secrets_path = root / "native/secrets.json"
        settings = json.loads(secrets_path.read_text()) if secrets_path.is_file() else {}
        token = settings.get("conductor_api_token") if isinstance(settings, dict) else None
        if not isinstance(token, str) or not token.startswith("fx-"):
            raise ValueError("--account-listener requires a synthetic fx- account token in the fixture")
    binary = root / BUNDLE / "MacOS/Conductor"
    checked(["codesign", "--verify", "--deep", "--strict", binary.parents[2]])
    if args.record_set and (root / BUNDLE / "Resources/wf-conductor-native").read_text() != NATIVE_BRIDGE:
        raise ValueError("Prepare the fixture with this launcher before recording")
    script = args.script.resolve(strict=True)
    prepare_js = args.prepare_js.read_text() if args.prepare_js else None
    output = args.out.resolve()
    if output.exists():
        raise ValueError("Use a new --out directory for each run")
    with (root / "fixture.lock").open("a") as lock, ExitStack() as stack:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        session = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="wfc-", dir="/tmp")))
        env = {**os.environ, "WF_BROWSER_SLOT": "conductor-fixture", "WF_REGISTRY_DIR": str(session),
               "WF_CONDUCTOR_PROFILE_ROOT": str(root / "renderer"), "WF_CONDUCTOR_NATIVE_ROOT": str(root / "native"),
               "WF_CONDUCTOR_SESSION": str(session), "WF_CONDUCTOR_MODE": args.mode, "TMPDIR": str(session),
               "CONDUCTOR_ISOLATED_TEST_MODE": "1", "CONDUCTOR_HONEYCOMB_LOGS_DISABLED": "true"}
        offscreen_proof = session / "offscreen.json"
        env.pop("WF_CONDUCTOR_OFFSCREEN_PROOF", None)
        if args.offscreen:
            env["WF_CONDUCTOR_OFFSCREEN_PROOF"] = str(offscreen_proof)
        env.pop("WF_CONDUCTOR_ACCOUNT_ORIGIN", None)
        if account_port is not None:
            env["WF_CONDUCTOR_ACCOUNT_ORIGIN"] = f"http://127.0.0.1:{account_port}"
        if args.publish:
            env.setdefault("WF_TEST_RUNS_DIR", str(output.with_name(output.name + "-bundles")))
            env.setdefault("WF_SITE", "conductor-fixture")
        listener = args.listener
        replay = None
        if args.mode == "replay":
            cassette = args.set.resolve(strict=True)
            ready = session / "replay-ready"
            command = [MIMIC, "mimic", "proxy", "replay", cassette, "--listen", "127.0.0.1:0",
                       "--ready", ready, "--fail-fast", "--mask", masks]
            if args.reply_path:
                command.extend(["--reply-path", args.reply_path])
            replay = stack.enter_context(process(command, env, stdout=subprocess.PIPE))
            listener = wait_for(replay, "Mimic replay", lambda: json.loads(ready.read_text())["listen"])
        if listener is not None:
            port = port_number(listener)
            env["WF_CONDUCTOR_PORT"] = str(port)

        recorder = None
        if args.record_set:
            env["WF_CONDUCTOR_RECORD"] = "1"
        else:
            env.pop("WF_CONDUCTOR_RECORD", None)
        port_file = root / PROFILE / "DevToolsActivePort"
        port_file.unlink(missing_ok=True)
        launch = [binary, "--remote-debugging-address=127.0.0.1", "--remote-debugging-port=0", "--use-mock-keychain"]
        if args.offscreen:
            launch.append("--disable-gpu-shader-disk-cache")
        with process(launch, env, graceful=True) as app:
            if args.record_set:
                listener, recorder = start_recorder(app, stack, env, session, args.record_set.resolve(), masks)
            cdp, status, bundle = browser_journey(app, port_file, session, script, output,
                                                 args.publish, env, prepare_js)
        valid = (output / "report.json").is_file()
        native = session / "native-port"
        result = {"mode": args.mode, "cdpEndpoint": cdp, "proxyListener": listener,
                  "nativePort": int(native.read_text()) if native.is_file() else None,
                  "report": str(output / "report.json") if valid else None, "exit": status}
        if account_port is not None:
            result["accountListener"] = args.account_listener
        if not valid:
            result["error"] = "Browser harness did not produce a report"
        if args.offscreen:
            proof = json.loads(offscreen_proof.read_text()) if offscreen_proof.is_file() else {}
            result["offscreen"] = proof
            if proof.get("windowVisible") is not False or proof.get("offscreen") is not True:
                result["error"] = "The hidden Conductor renderer did not report an offscreen frame"
        if args.publish:
            result["bundle"] = bundle
            if bundle is None or not Path(bundle).is_file():
                result["error"] = "Browser harness did not publish a bundle"
        if recorder is not None:
            summary = proxy_result(recorder)
            result["recorded"] = {"ok": summary.get("ok", False), "interactions": summary.get("interactions", 0),
                                  "failures": summary.get("failures", [])}
            if recorder.returncode != 0 or not summary.get("ok"):
                result["error"] = summary.get("error", "Mimic recording failed")
        if replay is not None:
            summary = proxy_result(replay)
            if "mismatch_count" not in summary:
                result["error"] = "Mimic replay did not produce a summary"
            else:
                result["replay"] = {"mismatchCount": summary["mismatch_count"],
                                    "upstreamConnections": summary["upstream_connections"]}
                if replay.returncode != 0 or not summary["ok"]:
                    result["error"] = "Mimic replay reported a mismatch"
                    mismatches = summary.get("mismatches", [])
                    if mismatches:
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
    setup.add_argument("--app", type=Path, default=Path("/Applications/Conductor.app"))
    journey = sub.add_parser("run")
    journey.add_argument("mode", choices=["reference", "replay", "mapper"])
    journey.add_argument("root", type=Path)
    journey.add_argument("script", type=Path)
    journey.add_argument("--out", type=Path, required=True)
    journey.add_argument("--set", type=Path)
    journey.add_argument("--listener")
    journey.add_argument("--account-listener")
    journey.add_argument("--prepare-js", type=Path)
    journey.add_argument("--record-set", type=Path)
    journey.add_argument("--mask")
    journey.add_argument("--reply-path")
    journey.add_argument("--publish", action="store_true")
    journey.add_argument("--offscreen", action="store_true")
    args = parser.parse_args(sys.argv[4:])
    os.umask(0o077)
    signal.signal(signal.SIGTERM, interrupt)
    signal.signal(signal.SIGINT, interrupt)
    try:
        if sys.platform != "darwin":
            raise ValueError("Conductor Desktop fixtures require macOS")
        result = prepare(args) if args.verb == "prepare" else run(args)
        exit_code = result.get("exit", 0)
        if "error" in result:
            exit_code = exit_code or 2
    except Interrupted as error:
        result, exit_code = {"error": "Conductor fixture interrupted"}, 128 + error.args[0]
    except subprocess.CalledProcessError as error:
        result, exit_code = {"error": f"{Path(error.cmd[0]).name} exited {error.returncode}"}, 2
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        result, exit_code = {"error": str(error)}, 2
    print(json.dumps({"schema": "mimic-conductor/1", "ok": exit_code == 0, **result}))
    return exit_code if exit_code >= 0 else 1


if __name__ == "__main__":
    sys.exit(main())
