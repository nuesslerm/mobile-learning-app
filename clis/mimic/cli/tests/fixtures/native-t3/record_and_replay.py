"""Record and replay a synthetic native T3 chat through the simulator harness."""

import argparse
from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time
from urllib.request import urlopen

BUNDLE = "com.t3tools.t3code"
TITLE = "Mimic fixture chat"
MESSAGE = "MIMIC_PAIRING_FIXTURE_MESSAGE"
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[5]
CONFIG = REPO / "docs/plans/orca-mobile-interface/reference/t3/native-pair-and-open"


def run(args, env, cwd=REPO, *, startup_error=False, timeout=230):
    try:
        result = subprocess.run(args, env=env, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        raise RuntimeError(f"{Path(args[0]).name} timed out") from None
    if result.returncode:
        command = " ".join(str(part) for part in args[:3]) if len(args) >= 3 else str(args[0])
        detail = ""
        if startup_error:
            try:
                error = json_line(result.stdout).get("error")
                if isinstance(error, str):
                    detail = ": " + error.partition("\n")[0][:800]
            except (ValueError, IndexError):
                pass
        raise RuntimeError(f"{command} exited {result.returncode}{detail}")
    return result.stdout


def json_line(stdout):
    return json.loads(stdout.strip().splitlines()[-1])


def wait(get, process):
    end = time.monotonic() + 45
    while time.monotonic() < end:
        if process.poll() is not None:
            raise RuntimeError(f"{Path(process.args[0]).name} exited before readiness")
        try:
            if value := get():
                return value
        except (OSError, ValueError):
            pass
        time.sleep(0.2)
    raise TimeoutError(f"{Path(process.args[0]).name} did not become ready")


def listening(url):
    with urlopen(url, timeout=1) as response:
        return response.status == 200


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=12)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)


def start(args, directory, name, env, cwd=REPO):
    with (directory / f"{name}.log").open("w") as log:
        return subprocess.Popen(args, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log)


def seed(t3, scratch):
    home = scratch / "home"
    project = scratch / "fixture"
    base = scratch / "reference-state"
    stubs = home / "bin"
    stubs.mkdir(parents=True)
    project.mkdir()
    for name in ("claude", "codex", "opencode", "tailscale"):
        path = stubs / name
        path.write_text('#!/bin/sh\nif [ "$1" = --version ]; then echo 2.1.48; exit 0; fi\nexit 1\n')
        path.chmod(0o700)
    env = {"HOME": str(home), "USER": "fixture", "XDG_CONFIG_HOME": str(home / ".config"),
           "PATH": f"{stubs}:/usr/bin:/bin", "NO_PROXY": "127.0.0.1"}
    run(["git", "init", "-q", project], env)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"http://127.0.0.1:{port}"
    process = start([t3, "serve", "--base-dir", base, "--host", "127.0.0.1", "--port", str(port)],
                    scratch, "reference", env, project)
    try:
        wait(lambda: listening(url), process)

        def remote(*args):
            return run([t3, *args, "--base-dir", base], env, project)

        remote("project", "add", "--title", "Mimic pairing fixture", project)
        thread = json_line(remote("thread", "start", "--json", "--provider", "claudeAgent", "--model", "sonnet",
                                  "--title", TITLE, project, MESSAGE))["threadId"]
        assert MESSAGE in remote("thread", "show", "--json", thread)
        code = re.search(r"(?m)^Token: (.+)$", remote("pair", "--label", "Native test", "--ttl", "10m"))[1].strip()
        return process, url, code
    except BaseException:
        stop(process)
        raise


@contextmanager
def ready_simulator(wf, source, name, env):
    source_args = ["--apps-from", source] if source else []
    prepared = json_line(run([wf, "test", "prepare-ios", "--fresh", name, *source_args,
                              "--clear-keychain", "--scheme", f"t3code={BUNDLE}"], env, timeout=900))
    device = prepared["udid"]
    assert prepared["created"] and prepared["clearedKeychain"]

    def ios(verb, *args):
        return json_line(run([wf, "ios", verb, *args, "--driver", "appium", "--device", device], env,
                             startup_error=verb == "open-link"))

    try:
        ios("open-link", "t3code://")
        ios("assert-visible", "No environments connected")
        yield device, ios
    finally:
        run([wf, "test", "prepare-ios", "--stop-automation", device, "--shutdown"], env)


def report_chat_failure(raw, bundles, ios):
    facts = {"phase": raw.name, "script": "open-chat.lua", "reportProduced": False}
    try:
        report = json.loads((raw / "report.json").read_text())
        message = str(report.get("message", ""))
        source = re.search(r"open-chat[.]lua:(\d+):", message)
        facts.update(reportProduced=True, line=int(source[1]) if source else None,
                     recordingProduced=bool(report.get("recordings")))
        facts["reason"] = next((reason for reason in ("timed out", "cannot stop the recording", "no recording",
                                                     "cannot start the recording", "cannot receive the tap")
                                if reason in message or any(reason in note for note in report.get("notes", []))),
                               "unclassified")
    except (OSError, ValueError) as error:
        facts["reportReadError"] = type(error).__name__
    labels = ("Back", "Chats", "Environments, 1", "Add environment", TITLE, MESSAGE)
    try:
        visible = [row.get("AXLabel") or "" for row in ios("hierarchy")["result"] if row.get("visible")]
        facts["visible"] = [label for label in labels if any(label in value for value in visible)]
    except (RuntimeError, ValueError, OSError, KeyError):
        facts["hierarchyUnavailable"] = True
    bundles.mkdir(parents=True, exist_ok=True)
    (bundles / f"{raw.name}-failure.json").write_text(json.dumps(facts, indent=2))
    print(json.dumps(facts), flush=True)


def drive(wf, device, ios, address, code, output, env, bundles):
    ios("tap-on", "Add environment")
    for label, value in (("Address", address), ("Code", code)):
        ios("tap-on", label)
        ios("input-text", value, "--replace", "--label", f"fixture {label.lower()}")
    button = next(row for row in ios("hierarchy")["result"]
                  if row["type"] == "XCUIElementTypeButton" and row["AXLabel"] == "Add environment"
                  and row["visible"] and row["enabled"])
    frame = button["frame"]
    ios("tap-on", "--point", f'{frame["x"] + frame["width"] / 2},{frame["y"] + frame["height"] / 2}')
    ios("assert-visible", "Environments, 1")
    try:
        run([wf, "ios", "test", HERE / "open-chat.lua", "--driver", "appium", "--device", device,
             "--test-output-dir", output], env)
    except RuntimeError:
        report_chat_failure(output, bundles, ios)
        raise


def publish(wf, raw, output, env):
    sanitized = raw.with_name(raw.name + "-sanitized")
    sanitized.mkdir()
    report = json.loads((raw / "report.json").read_text())
    assert report["ok"] and report["platform"] == "ios"
    report = {key: report[key] for key in ("schema", "verdict", "ok", "exitCode", "platform", "sha",
              "durationS", "startedMs", "finishedMs", "started", "finished") if key in report}
    report["device"] = "disposable-ios-simulator"
    report["recordDir"] = "."
    report["script"] = f"native-t3-{raw.name}/open-chat.lua"
    report["recordings"] = [{"path": "run.mp4", "href": "run.mp4"}]
    (sanitized / "report.json").write_text(json.dumps(report))
    # The status bar and navigation header can show the runner's name.
    run(["ffmpeg", "-v", "error", "-i", raw / "run.mp4", "-an", "-vf",
         "drawbox=x=0:y=0:w=iw:h=ih*0.15:color=black:t=fill", "-c:v", "libx264",
         "-pix_fmt", "yuv420p", sanitized / "run.mp4"], env)
    published = json_line(run([wf, "test", "publish", sanitized, "--no-record", "--out", output], env))
    bundle = json.loads(Path(published["bundle"]).read_text())
    assert bundle["readBack"]["ok"] and bundle["recordings"] == ["run.mp4"]
    print(json.dumps({"phase": raw.name, "runId": bundle["runId"], "seconds": report["durationS"]}), flush=True)


def main(wf, t3, simulator, output):
    env = os.environ | {"WF_IOS_DRIVER": "appium", "WF_IOS_APP_ID": BUNDLE, "WF_USAGE": "off"}
    with tempfile.TemporaryDirectory(prefix="wf-native-t3-", dir=os.getenv("RUNNER_TEMP")) as directory:
        scratch = Path(directory).resolve()
        # Retain the leaf hierarchy so the recording's relative pin still resolves.
        cassette = scratch / CONFIG.relative_to(REPO)
        cassette.mkdir(parents=True)
        for name in ("rules.json", "mimic.toml"):
            (cassette / name).write_bytes((CONFIG / name).read_bytes())
        pin = Path("tooling/t3-conformance/t3-pin.json")
        (scratch / pin).parent.mkdir(parents=True)
        (scratch / pin).write_bytes((REPO / pin).read_bytes())
        with ExitStack() as cleanup:
            for phase in ("record", "replay"):
                name = f"mimic-native-{phase}-{scratch.name[-8:]}"
                with ready_simulator(wf, simulator, name, env) as (device, ios):
                    if phase == "record":
                        ref, url, token = seed(t3, scratch)
                        cleanup.callback(stop, ref)
                    ready = scratch / f"{phase}.json"
                    mask = f"{scratch}=/fixture/reference"
                    mode = ["record", "--set", cassette, "--upstream", url, "--preset", "t3"] if phase == "record" else ["replay", cassette]
                    proxy = start([wf, "mimic", "proxy", *mode, "--mask", mask, "--ready", ready, "--duration", "300"], scratch, phase, env)
                    try:
                        address = wait(lambda: json.loads(ready.read_text())["listen"], proxy)
                        drive(wf, device, ios, address,
                              token if phase == "record" else "TESTPAIR109X", scratch / phase, env, Path(output))
                    finally:
                        stop(proxy)
                result = json_line((scratch / f"{phase}.log").read_text())
                assert result["ok"]
                if phase == "record":
                    stop(ref)
                    try:
                        listening(url)
                    except OSError:
                        pass
                    else:
                        raise RuntimeError("Reference still listening before offline replay")
                    text = (cassette / "interactions.jsonl").read_text().replace("fixture-host.fixture-tailnet.ts.net", "")
                    assert token not in text and str(scratch) not in text and ".ts.net" not in text
                    assert json_line(run([wf, "mimic", "verify", cassette], env))["ok"]
                else:
                    assert result["mismatch_count"] == result["upstream_connections"] == 0
                publish(wf, scratch / phase, output, env)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wf")
    parser.add_argument("t3")
    parser.add_argument("simulator", nargs="?", help="use this simulator’s model and runtime")
    parser.add_argument("output")
    args = parser.parse_args()
    main(args.wf, args.t3, args.simulator, args.output)
