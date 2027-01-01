"""Provision the hosted test device and lend a clean Expo experience to one journey."""
import argparse
from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import urllib.request
import uuid
import xml.etree.ElementTree as ET

RUNTIME = "com.apple.CoreSimulator.SimRuntime.iOS-27-0"
MODEL = "com.apple.CoreSimulator.SimDeviceType.iPhone-17"
EXPO = "host.exp.Exponent"
VERSION = "58.0.7"
ARCHIVE = f"Expo-Go-{VERSION}.tar.gz"
DOWNLOAD = f"https://github.com/expo/expo-go-releases/releases/download/Expo-Go-{VERSION}/{ARCHIVE}"
SHA256 = "17ab20f856c72690a750e79826ab5c90550a1441b1d1d67db6cd252af979b903"
FIXED_STATUS_BAR = ("override", "--time", "9:41", "--dataNetwork", "wifi", "--wifiBars", "3", "--cellularBars", "4",
                    "--batteryState", "charged", "--batteryLevel", "100")


def sim(*args):
    # simctl gives no answer from the simulator when CoreSimulator's service is rewriting its device pairs (it aborts with
    # "Invalid parameter not satisfying: devicePair") or has just died ("server died"): the service returns, so the command is asked again
    for attempt in range(3):
        result = subprocess.run(["xcrun", "simctl", *args], text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if result.returncode == 0:
            return result.stdout.strip()
        unanswered = result.returncode == -signal.SIGABRT or "server died" in result.stderr
        if not unanswered or attempt == 2:
            sys.stderr.write(result.stderr)
            raise subprocess.CalledProcessError(result.returncode, result.args, result.stdout, result.stderr)
        time.sleep(3)


def boot(udid):
    state = next((d["state"] for rows in json.loads(sim("list", "devices", "-j"))["devices"].values() for d in rows if d["udid"] == udid), None)
    if state != "Booted":
        sim("boot", udid)
    subprocess.run(["xcrun", "simctl", "bootstatus", udid, "-b"], check=True, stdout=sys.stderr)


def install(udid, app):
    try:
        sim("install", udid, str(app))
    except subprocess.CalledProcessError as error:
        # a service that died took the booted device down with it: the answer it gives next is that the device is shut down
        if "Shutdown" not in (error.stderr or ""):
            raise
        boot(udid)
        sim("install", udid, str(app))


def quiet_dev_menu(udid):
    """Expo Go's own developer button floats over the app's top right corner and its first-run sheet over everything: both off."""
    prefs = Path(sim("get_app_container", udid, EXPO, "data")) / "Library/Preferences" / (EXPO + ".plist")
    prefs.parent.mkdir(parents=True, exist_ok=True)
    settings = plistlib.loads(prefs.read_bytes()) if prefs.exists() else {}
    settings.update(EXDevMenuShowFloatingActionButton=False, EXDevMenuIsOnboardingFinished=True)
    prefs.write_bytes(plistlib.dumps(settings, fmt=plistlib.FMT_BINARY))


def device_info(udid):
    rows = json.loads(sim("list", "devices", "available", "-j"))["devices"].get(RUNTIME, [])
    found = next((d for d in rows if d["udid"] == udid and d["deviceTypeIdentifier"] == MODEL), None)
    if found is None or found["state"] != "Booted":
        raise ValueError(f"Expected a booted iPhone 17 on iOS 27.0 for {udid}")
    return found


def install_expo_go(udid):
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        archive = folder / ARCHIVE
        print(f"Downloading Expo Go {VERSION}", file=sys.stderr, flush=True)
        # the download is 200 MB from a CDN: a dropped connection (BrokenPipeError, run 46288797933) gets two more tries
        for attempt in range(3):
            try:
                urllib.request.urlretrieve(DOWNLOAD, archive)
                break
            except OSError as error:
                if attempt == 2:
                    raise
                print(f"Expo Go download failed ({error}); trying again", file=sys.stderr, flush=True)
                time.sleep(5)
        if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
            raise ValueError("Expo Go simulator download failed checksum verification")
        app = folder / "Expo Go.app"
        app.mkdir()
        subprocess.run(["tar", "-xzf", archive, "-C", app], check=True)
        boot(udid)
        print(f"Installing Expo Go {VERSION} on {udid}", file=sys.stderr, flush=True)
        install(udid, app)


def prepare(udid):
    if not udid:
        if os.getenv("WF_CI") != "true":
            raise ValueError("Local runs require --device <UDID>")
        xcode = subprocess.check_output(["xcodebuild", "-version"], text=True).strip()
        print(f"{xcode}\nChecking {RUNTIME} for {MODEL}", file=sys.stderr, flush=True)
        runtimes = json.loads(sim("list", "runtimes", "-j"))["runtimes"]
        runtime = next((r for r in runtimes if r["identifier"] == RUNTIME and r["isAvailable"]), None)
        if runtime is None:
            raise ValueError(f"The runner has no available {RUNTIME}")
        udid = sim("create", "tamil", MODEL, RUNTIME)
        print(f"Booting {udid} with {runtime['name']} ({runtime['buildversion']})", file=sys.stderr, flush=True)
        sim("boot", udid)
        install_expo_go(udid)
        # A fresh simulator may expose only an empty AXApplication until these are on before app launch.
        for key in ("AccessibilityEnabled", "ApplicationAccessibilityEnabled"):
            sim("spawn", udid, "defaults", "write", "com.apple.Accessibility", key, "-bool", "true")
        # CoreSimulatorBridge opens update links. Its first-open prompt belongs to SpringBoard.
        sim("spawn", udid, "defaults", "write", "com.apple.launchservices.schemeapproval",
            "com.apple.CoreSimulator.CoreSimulatorBridge-->exp", "-string", EXPO)
        quiet_dev_menu(udid)
        sim("launch", udid, EXPO)
    else:
        boot(udid)
    manifest = simulator_manifest(udid)
    if os.getenv("WF_IOS_XCTEST_DRIVER") == "1":
        import xcui
        xcui.start(udid, os.environ["WF_IOS_INPUT_RUNNER"])
    print(json.dumps(manifest))


def installed_app(udid, bundle):
    """The .app of a bundle id inside a simulator's data, read from disk so the device need not be booted."""
    root = Path.home() / "Library/Developer/CoreSimulator/Devices" / udid / "data/Containers/Bundle/Application"
    for plist in root.glob("*/*.app/Info.plist"):
        info = plistlib.loads(plist.read_bytes())
        if info.get("CFBundleIdentifier") == bundle:
            return plist.parent, info.get("CFBundleShortVersionString", "")
    return None, ""


def fresh(name, source, bundles, schemes=(), reset=(), clear_keychain=False, expo_go=False):
    """Prepare a separate simulator. A source supplies its model, runtime and requested apps."""
    devices = [dict(d, runtime=runtime) for runtime, rows in json.loads(sim("list", "devices", "available", "-j"))["devices"].items() for d in rows]
    origin = next((d for d in devices if source in (d["udid"], d["name"])), None)
    if source and origin is None:
        raise ValueError(f"No simulator is named {source}")
    if bundles and not origin:
        raise ValueError("--app needs --apps-from <device>")
    model = origin["deviceTypeIdentifier"] if origin else MODEL
    runtime = origin["runtime"] if origin else RUNTIME
    target = next((d for d in devices if d["name"] == name), None)
    if origin and target and target["udid"] == origin["udid"]:
        raise ValueError("The fresh simulator must differ from the read-only source")
    if target and not source and (target["deviceTypeIdentifier"], target["runtime"]) != (model, runtime):
        raise ValueError(f"{name} already exists with a different model or runtime")
    udid = target["udid"] if target else sim("create", name, model, runtime)
    boot(udid)
    if clear_keychain:
        sim("keychain", udid, "reset")
    apps = []
    for bundle in bundles:
        if bundle in reset:
            # An app's pairings and caches go with it: the next install starts as a new user's.
            subprocess.run(["xcrun", "simctl", "uninstall", udid, bundle], check=True, stdout=sys.stderr)
        app, version = (None, "") if bundle in reset else installed_app(udid, bundle)
        if app is None:
            app, version = installed_app(origin["udid"], bundle)
            if app is None:
                raise ValueError(f"{source} has no app {bundle}")
            print(f"Installing {bundle} {version} on {name}", file=sys.stderr, flush=True)
            sim("install", udid, str(app))
        apps.append({"bundle": bundle, "version": version})
    if expo_go:
        _, version = installed_app(udid, EXPO)
        if version != VERSION:
            install_expo_go(udid)
        apps.append({"bundle": EXPO, "version": VERSION})
        schemes = [*schemes, f"exp={EXPO}"]
    if expo_go or EXPO in bundles:
        quiet_dev_menu(udid)
    for key in ("AccessibilityEnabled", "ApplicationAccessibilityEnabled"):
        sim("spawn", udid, "defaults", "write", "com.apple.Accessibility", key, "-bool", "true")
    # CoreSimulatorBridge opens links. Its first-open prompt per scheme belongs to SpringBoard, where no test can tap it.
    for scheme, bundle in (pair.split("=", 1) for pair in schemes):
        sim("spawn", udid, "defaults", "write", "com.apple.launchservices.schemeapproval",
            f"com.apple.CoreSimulator.CoreSimulatorBridge-->{scheme}", "-string", bundle)
    print(json.dumps({"device": name, "udid": udid, "model": model, "runtime": runtime,
                      "created": target is None, "appsFrom": origin["name"] if origin else None, "apps": apps, "schemes": list(schemes),
                      **({"clearedKeychain": True} if clear_keychain else {})}))


def simulator_manifest(udid):
    device = device_info(udid)
    app = Path(sim("get_app_container", udid, EXPO, "app"))
    version = plistlib.loads((app / "Info.plist").read_bytes())["CFBundleShortVersionString"]
    if version != VERSION:
        raise ValueError(f"Expected Expo Go {VERSION} on {udid}, found {version}")
    return {"device": device["name"], "udid": udid, "model": MODEL, "runtime": RUNTIME,
                      "expoGo": version, "xcode": subprocess.check_output(["xcodebuild", "-version"], text=True).strip()}


def stop_expo(udid):
    # terminate exits nonzero when the app is already down.
    result = subprocess.run(["xcrun", "simctl", "terminate", udid, EXPO], capture_output=True, text=True)
    if result.returncode and not any(s in result.stderr for s in ("found nothing to terminate", "No such process")):
        raise RuntimeError(result.stderr)


@contextmanager
def clean_experience(udid):
    root = Path(sim("get_app_container", udid, EXPO, "data"))
    scope = root / "Documents/ExponentExperienceData/@nuesslerm/mla-tamagui"
    scope.parent.mkdir(parents=True, exist_ok=True)
    backup = root / ".wf-mla-original"
    journal = root / ".wf-mla-case"
    with (root / ".wf-mla.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        stop_expo(udid)

        def restore():
            if journal.exists():
                # On interruption between journaling and rename, the original is still in place.
                if backup.exists() or journal.read_text() == "empty":
                    if scope.exists():
                        scope.rename(root / f".wf-expired-{uuid.uuid4()}")
                    if backup.exists():
                        backup.rename(scope)
                journal.unlink()
            for old in root.glob(".wf-expired-*"):
                shutil.rmtree(old)

        restore()
        journal.write_text("original" if scope.exists() else "empty")
        if scope.exists():
            scope.rename(backup)
        try:
            yield
        finally:
            stop_expo(udid)
            restore()


def configure_android_dev_menu(adb):
    prefs = "/data/user/0/host.exp.exponent/shared_prefs/expo.modules.devmenu.sharedpreferences.xml"
    existing = subprocess.check_output([*adb, f'if [ -f {prefs} ]; then cat {prefs}; else echo "<map/>"; fi'])
    root = ET.fromstring(existing)
    changed = False
    for name, value in {"showFab": "false", "showsAtLaunch": "false", "isOnboardingFinished": "true"}.items():
        entry = root.find(f"./boolean[@name='{name}']")
        if entry is None:
            entry = ET.SubElement(root, "boolean", name=name)
        if entry.get("value") != value:
            entry.set("value", value)
            changed = True
    if changed:
        directory = "/data/user/0/host.exp.exponent"
        write = (f'set -e; cd {directory}; mkdir -p shared_prefs; cat > {prefs}; '
                 f'chown "$(stat -c %u .):$(stat -c %g .)" shared_prefs {prefs}; '
                 f'chmod 660 {prefs}; restorecon shared_prefs {prefs}')
        subprocess.run([*adb, write], input=ET.tostring(root, encoding="utf-8"), check=True)


def back_online(adb, seconds):
    """After a snapshot load the emulator runs on while adb can lose it for good ("device not found" with qemu alive, 28 Nov): the
    server is started again, twice, so it looks for the emulator's port anew, before the device counts as gone."""
    started = time.monotonic()
    restarts = [20, 60]
    while time.monotonic() - started < seconds:
        if subprocess.run([*adb, "get-state"], capture_output=True, text=True).stdout.strip() == "device":
            return
        if restarts and time.monotonic() - started >= restarts[0]:
            restarts.pop(0)
            subprocess.run(["adb", "kill-server"], capture_output=True)
            subprocess.run(["adb", "start-server"], capture_output=True)
        time.sleep(1)
    raise subprocess.SubprocessError(f"adb did not find {adb[2]} again within {seconds} s of the snapshot load")


def prepare_android_learner(device, base, manifest):
    adb = ["adb", "-s", device]
    revision = hashlib.sha256(base.encode()).hexdigest()[:16]
    name = "wf-learner-" + revision
    directory = Path(os.environ["WF_TEMP_DIR"]) / f"{device}-{name}"
    directory.mkdir(exist_ok=True)
    saved = directory / "saved"

    def snapshot(operation):
        result = subprocess.check_output([*adb, "emu", "avd", "snapshot", operation, name], text=True)
        if any(line.lstrip().startswith("KO") for line in result.splitlines()):
            raise RuntimeError(f"Could not {operation} learner snapshot: {result}")

    if saved.exists():
        try:
            snapshot("load")
            back_online(adb, 120)
        except (RuntimeError, subprocess.SubprocessError):
            log = Path(os.environ["WF_TEMP_DIR"]) / "emulator.log"
            lines = log.read_text(errors="replace").splitlines()[-60:] if log.exists() else ["no emulator.log"]
            alive = subprocess.run(["pgrep", "-fl", "qemu-system"], capture_output=True, text=True).stdout.strip() or "no emulator process"
            seen = subprocess.run(["adb", "devices"], capture_output=True, text=True).stdout.strip()
            print("The emulator after the snapshot load:", *lines, "Its process: " + alive, "adb sees: " + seen, sep="\n", file=sys.stderr, flush=True)
            raise
        return
    shell = [*adb, "shell"]
    # Expo Go’s ScopedContext puts learner files and preferences under the encoded experience key.
    subprocess.run([*shell, """set -e
am force-stop host.exp.exponent
cd /data/user/0/host.exp.exponent
for dir in files/ExperienceData/*; do
  [ -d "$dir" ] || continue
  scope=${dir##*/}
  rm -f -- databases/"$scope"-* shared_prefs/"$scope"-*
  rm -rf -- "cache/ExperienceData/$scope" "no_backup/ExperienceData/$scope" "$dir"
  echo "Reset Expo learner scope $scope"
done
rm -f -- databases/RKStorage*
"""], check=True)
    configure_android_dev_menu(shell)
    preflight = directory / "preflight"
    with (directory / "preflight.log").open("w") as logfile:
        subprocess.run(["wf", "android", "test", "e2e/support/native-ready.lua", "--device", device,
                        "--env", f"base={base}", "--test-output-dir", str(preflight), "--publish"],
                       check=True, stdout=logfile, stderr=subprocess.STDOUT,
                       env={**os.environ, "WF_NATIVE_DEVICE_INFO": json.dumps(manifest),
                            "WF_RUN_TIMING": str(preflight / "timing.jsonl")})
    # The checkpoint contains the verified library and its empty learner data, including JS memory.
    snapshot("save")
    listed = subprocess.check_output([*adb, "emu", "avd", "snapshot", "list"], text=True)
    if name not in listed:
        raise RuntimeError(f"Emulator did not retain learner snapshot {name}: {listed}")
    saved.touch()


def paired_desktop(args):
    """A pairing link of the desktop `wf test backends up --only agent-desktop` started, for the case that pairs with one."""
    if "case=paired" not in args.command:
        return []
    state = Path(__file__).resolve().parents[2] / ".agents/tmp/e2e-backends/backends.json"
    desktop = next((b for b in json.loads(state.read_text())["backends"] if b["name"] == "agent-desktop"), None) if state.exists() else None
    if desktop is None:
        raise ValueError("case=paired needs a desktop: wf test backends up --only agent-desktop")
    url = desktop["url"]
    if args.platform == "android":
        # The app takes plain http only from this device, so a port of the emulator is sent on to the runner's.
        # The emulator picks it (tcp:0): the runner's number can be in use there.
        port = subprocess.check_output(["adb", "-s", args.device, "reverse", "tcp:0", f"tcp:{desktop['port']}"], text=True).strip()
        url = f"http://127.0.0.1:{int(port)}"
    minted = subprocess.check_output([*shlex.split(desktop["mint"]), "--base-url", url], text=True)
    return ["--env", "pair_url=" + json.loads(minted)["url"], "--env", "reply=" + desktop["reply"]]


def run_case(args):
    if args.platform == "ios":
        prepared = os.getenv("WF_NATIVE_DEVICE_INFO")
        if prepared and os.getenv("WF_CI") == "true":
            manifest = json.loads(prepared)
            if (manifest.get("udid"), manifest.get("model"), manifest.get("runtime"), manifest.get("expoGo")) != (
                    args.device, MODEL, RUNTIME, VERSION):
                raise ValueError("Prepared simulator details do not match the selected test device")
        else:
            manifest = simulator_manifest(args.device)
        with clean_experience(args.device):
            # LaunchServices can time out while dispatching a URL to a terminated Expo Go.
            sim("launch", args.device, EXPO)
            env = {**os.environ, "WF_NATIVE_DEVICE_INFO": json.dumps(manifest)}
            return subprocess.call([*args.command, *paired_desktop(args)], env=env)
    if not (os.getenv("WF_CI") == "true" and args.device.startswith("emulator-")):
        raise ValueError("Android learner suites require a hosted emulator")
    adb = ["adb", "-s", args.device, "shell"]
    def prop(key):
        return subprocess.check_output([*adb, "getprop", key], text=True).strip()
    package_info = subprocess.check_output([*adb, "dumpsys", "package", "host.exp.exponent"], text=True)
    version = next(line.strip().split("=", 1)[1] for line in package_info.splitlines() if "versionName=" in line)
    manifest = {"udid": args.device, "model": prop("ro.product.model"), "runtime": prop("ro.build.version.release"),
                "sdk": prop("ro.build.version.sdk"), "expoGo": version}
    prepare_android_learner(args.device, os.environ["WF_NATIVE_UPDATE_BASE"], manifest)
    status = subprocess.call([*args.command, *paired_desktop(args)], env={**os.environ, "WF_NATIVE_DEVICE_INFO": json.dumps(manifest)})
    if status and os.getenv("WF_RUN_TIMING"):
        diagnostics = Path(os.environ["WF_RUN_TIMING"]).with_name("android-process.log")
        with diagnostics.open("w") as output:
            for command in (["dumpsys", "activity", "exit-info", "host.exp.exponent"],
                            ["logcat", "-b", "crash", "-d", "-t", "100"]):
                subprocess.run([*adb, *command], stdout=output, stderr=subprocess.STDOUT)
    return status


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    verbs = parser.add_subparsers(dest="verb", required=True)
    prepare_verb = verbs.add_parser("prepare")
    target = prepare_verb.add_mutually_exclusive_group()
    target.add_argument("--device")
    target.add_argument("--stop-automation", metavar="UDID")
    target.add_argument("--build-input", action="store_true")
    target.add_argument("--fresh", metavar="NAME")
    prepare_verb.add_argument("--shutdown", action="store_true")
    prepare_verb.add_argument("--orientation", choices=("portrait", "landscape-left", "landscape-right"))
    prepare_verb.add_argument("--reduce-motion", choices=("on", "off"))
    prepare_verb.add_argument("--status-bar", choices=("fixed", "live"))
    prepare_verb.add_argument("--expo-go", action="store_true")
    prepare_verb.add_argument("--apps-from", metavar="DEVICE")
    prepare_verb.add_argument("--app", action="append", default=[], metavar="BUNDLE")
    prepare_verb.add_argument("--scheme", action="append", default=[], metavar="SCHEME=BUNDLE")
    prepare_verb.add_argument("--reset", action="append", default=[], metavar="BUNDLE")
    prepare_verb.add_argument("--clear-keychain", action="store_true")
    case = verbs.add_parser("case")
    case.add_argument("--platform", choices=("ios", "android"), required=True)
    case.add_argument("--device", required=True)
    case.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.verb == "prepare":
        if args.shutdown and not args.stop_automation:
            parser.error("--shutdown requires --stop-automation UDID")
        if args.clear_keychain and not args.fresh:
            parser.error("--clear-keychain requires a disposable --fresh simulator")
        if args.expo_go and (not args.fresh or EXPO in args.app):
            parser.error("--expo-go requires --fresh and supplies Expo Go itself")
        sys.path.insert(0, str(Path(__file__).resolve().parent / "src/infrastructure/ios"))
        if args.orientation:
            if not args.device:
                parser.error("--orientation requires --device UDID")
            import xcui
            session = json.loads(xcui.state_file(args.device).read_text())
            xcui.call(Path(session["folder"]), "orientation", value=args.orientation)
            print(json.dumps({"device": args.device, "orientation": args.orientation}))
            return 0
        if args.reduce_motion:
            if not args.device:
                parser.error("--reduce-motion requires --device UDID")
            # An app reads the setting at launch: relaunch it afterwards.
            sim("spawn", args.device, "defaults", "write", "com.apple.Accessibility", "ReduceMotionEnabled",
                "-bool", "true" if args.reduce_motion == "on" else "false")
            print(json.dumps({"device": args.device, "reduceMotion": args.reduce_motion == "on"}))
            return 0
        if args.status_bar:
            if not args.device:
                parser.error("--status-bar requires --device UDID")
            sim("status_bar", args.device, *(FIXED_STATUS_BAR if args.status_bar == "fixed" else ("clear",)))
            print(json.dumps({"device": args.device, "statusBar": args.status_bar}))
            return 0
        if args.stop_automation:
            try:
                if os.getenv("WF_IOS_DRIVER") == "appium":
                    from appium import Appium
                    Appium(args.stop_automation).perform(["stop-session"])
                else:
                    import xcui
                    xcui.stop(args.stop_automation)
            finally:
                if args.shutdown:
                    sim("shutdown", args.stop_automation)
            print(json.dumps({"stopped": args.stop_automation}))
            return
        elif args.build_input:
            bridge = Path(__file__).parent / "src/infrastructure/ios/bridge.py"
            return subprocess.call([sys.executable, bridge, "--build-input"])
        if args.fresh:
            fresh(args.fresh, args.apps_from, args.app, args.scheme, args.reset, args.clear_keychain, args.expo_go)
            return 0
        prepare(args.device)
        return 0
    # The parent runner signals the whole process group, including the child.
    # Keep the wrapper alive until the child has closed its report and storage.
    signal.signal(signal.SIGTERM, lambda *_: None)
    return run_case(args)


if __name__ == "__main__":
    sys.exit(main())
