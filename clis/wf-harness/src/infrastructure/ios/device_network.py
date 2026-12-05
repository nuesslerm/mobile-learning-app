"""Scoped proxy and trust changes for a disposable iOS Simulator."""
import argparse
import fcntl
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import re
import sqlite3
import ssl
import subprocess
import sys
import tempfile
import uuid
from contextlib import closing

# The simulator operations are shared with wf test prepare-ios.
sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
from ios_simulator import boot, sim

FINGERPRINT = re.compile(r"sha256:([0-9a-f]{64})")
PROXY_KEYS = {
    "HTTPEnable", "HTTPProxy", "HTTPPort", "HTTPSEnable", "HTTPSProxy", "HTTPSPort",
}


def simulator(udid):
    rows = json.loads(sim("list", "devices", "available", "-j"))["devices"]
    matches = [item for runtime, items in rows.items() if "SimRuntime.iOS-" in runtime
               for item in items if item["udid"].upper() == udid.upper()]
    if len(matches) != 1:
        raise ValueError("Select an available iOS simulator by UDID")
    return matches[0]


def trust_store(device):
    root = Path(device["dataPath"]) / "private/var/protected/trustd/private"
    return root / "TrustStore.sqlite3"


def certificate_data(file):
    data = sys.stdin.buffer.read() if file == "-" else Path(file).read_bytes()
    if data.startswith(b"-----BEGIN CERTIFICATE-----"):
        data = ssl.PEM_cert_to_DER_cert(data.decode("ascii"))
    if not data or len(data) > 1024 * 1024:
        raise ValueError("Expected a public PEM or DER certificate")
    return data


def certificate_present(store, digest):
    if not store.exists():
        return False
    with closing(sqlite3.connect(store.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        return bool(db.execute("SELECT 1 FROM tsettings WHERE sha256 = ?", (digest,)).fetchone())


def trust(args, device):
    store = trust_store(device)
    udid = device["udid"]
    if args.action == "add":
        cert = certificate_data(args.certificate)
        digest = hashlib.sha256(cert).digest()
        if not certificate_present(store, digest):
            if device["state"] != "Booted":
                raise ValueError("Boot the selected simulator before installing its CA")
            with tempfile.NamedTemporaryFile(suffix=".cer") as file:
                file.write(cert)
                file.flush()
                sim("keychain", udid, "add-root-cert", file.name)
        if not certificate_present(store, digest):
            raise ValueError("The simulator did not report the installed CA in its trust store")
    else:
        match = FINGERPRINT.fullmatch(args.fingerprint)
        if match is None:
            raise ValueError("Use a SHA-256 fingerprint in sha256:<64 lowercase hexadecimal digits> form")
        digest = bytes.fromhex(match[1])
        if args.action == "remove" and certificate_present(store, digest):
            was_booted = device["state"] == "Booted"
            # Remove exactly this root with trustd offline. simctl's reset would also remove unrelated keychain entries.
            if was_booted:
                sim("shutdown", udid)
            try:
                with closing(sqlite3.connect(store.resolve().as_uri() + "?mode=rw", uri=True)) as db, db:
                    db.execute("DELETE FROM tsettings WHERE sha256 = ?", (digest,))
            finally:
                if was_booted:
                    boot(udid)
    installed = certificate_present(store, digest)
    if args.action == "remove" and installed:
        raise ValueError("The simulator still reports the session CA after removal")
    return {"fingerprint": "sha256:" + digest.hex(), "trusted": installed}


def proxy_snapshot(file):
    text = sys.stdin.read() if file == "-" else Path(file).read_text()
    value = json.loads(text)
    if not isinstance(value, dict) or value.keys() - PROXY_KEYS:
        raise ValueError("Expected the result object from wf ios proxy get")
    for key, entry in value.items():
        if key.endswith("Proxy"):
            if not isinstance(entry, str):
                raise ValueError(f"Invalid value for {key}")
        elif key.endswith("Enable"):
            if type(entry) not in (int, bool) or entry not in (0, 1):
                raise ValueError(f"Invalid value for {key}")
        elif type(entry) is not int or not 0 <= entry <= 65535:
            raise ValueError(f"Invalid value for {key}")
    return value


def setup_schema(args):
    return "mimic-setup/1" if args.transparent_helper_source else "mimic-proxy-setup/1"


def setup(args):
    source = Path(__file__).with_name("managed_proxy.py").read_text()
    swift = Path(__file__).with_name("network_proxy.swift").read_text()
    sudo = ["/usr/bin/sudo"]
    if args.noninteractive:
        sudo.append("-n")
    install = ["/usr/bin/python3", "-I", "-c", source, "--install", args.service, source, swift]
    if args.transparent_helper_source:
        install.append(args.transparent_helper_source)
    print("Mimic proxy permissions for your macOS account", file=sys.stderr, flush=True)
    print(f"  Managed simulator proxy on {args.service!r}", file=sys.stderr, flush=True)
    print("    Changes only HTTP and HTTPS proxy settings on that service.", file=sys.stderr, flush=True)
    print("    Points them at a loopback listener or restores the saved settings.", file=sys.stderr, flush=True)
    if args.transparent_helper_source:
        print("  Transparent desktop proxy", file=sys.stderr, flush=True)
        print("    Creates a temporary loopback alias and a PF redirect between local TCP ports.", file=sys.stderr, flush=True)
        print("    Removes the alias and redirect when the lease ends.", file=sys.stderr, flush=True)
    print("One administrator prompt installs the root-owned helpers and their exact passwordless sudo rules.",
          file=sys.stderr, flush=True)
    result = subprocess.run([*sudo, *install])
    if result.returncode:
        print(json.dumps({"schema": setup_schema(args), "ok": False,
                          "error": "Mimic setup failed. See the installer diagnostics."}))
    return result.returncode


def managed_proxy(args):
    helper = "/Library/PrivilegedHelperTools/wf-mimic-ios-proxy.py"
    service_flag = "wifi" if args.service.casefold() == "wi-fi" else args.service
    setup_hint = f"Run wf mimic setup --service {service_flag!r}"
    request = {"action": args.action, "service": args.service, "session": args.managed_session}
    if args.action == "set":
        request["address"] = args.address
    if not Path(helper).is_file():
        raise ValueError(f"{setup_hint} to install the managed proxy helper")
    result = subprocess.run(["/usr/bin/sudo", "-n", "-k", "/usr/bin/python3", "-I", helper],
                            input=json.dumps(request), text=True, capture_output=True, timeout=100)
    if result.returncode:
        error = result.stderr.strip() or "macOS did not apply the proxy settings"
        if error.startswith("sudo:"):
            error += f". {setup_hint}"
        raise ValueError(error)
    return json.loads(result.stdout)


def proxy(args):
    if args.managed_session:
        if not args.allow_host_proxy:
            raise ValueError("Managed Mac proxy access requires --allow-host-proxy")
        return managed_proxy(args)
    settings = None
    if args.action != "get":
        if not args.allow_host_proxy and os.getenv("GITHUB_ACTIONS") != "true":
            raise ValueError("Changing the Mac proxy requires --allow-host-proxy")
        if args.action == "restore":
            if args.snapshot is None:
                raise ValueError("Use --snapshot with the result from wf ios proxy get")
            settings = proxy_snapshot(args.snapshot)
        else:
            host, _, port = args.address.rpartition(":")
            host = ipaddress.ip_address(host.strip("[]"))
            port = int(port)
            if not host.is_loopback or not 0 < port <= 65535:
                raise ValueError("The Mac proxy address must be a loopback address with a port")
            settings = {prefix + key: value for prefix in ("HTTP", "HTTPS")
                        for key, value in (("Enable", 1), ("Proxy", str(host)), ("Port", port))}
    source = Path(__file__).with_name("network_proxy.swift")
    command = ["/usr/bin/swift", str(source), args.service]
    if settings is not None and os.geteuid() != 0:
        command = ["/usr/bin/sudo", "-n", "--", *command]
    result = subprocess.run(command, input="" if settings is None else json.dumps(settings),
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        error = result.stderr.strip() or "macOS did not apply the proxy settings"
        if result.stderr.startswith("sudo:"):
            error += ". Authorize the Mac proxy change with sudo -v and retry"
        raise ValueError(error)
    return json.loads(result.stdout)


def main():
    parser = argparse.ArgumentParser(prog="wf ios")
    commands = parser.add_subparsers(dest="command", required=True)
    for command, actions in (("trust", ("get", "add", "remove")), ("proxy", ("get", "set", "restore"))):
        sub = commands.add_parser(command).add_subparsers(dest="action", required=True)
        if command == "proxy":
            installer = sub.add_parser("setup")
            installer.add_argument("--service", default="Wi-Fi")
            installer.add_argument("--noninteractive", action="store_true")
            installer.add_argument("--transparent-helper-source", help=argparse.SUPPRESS)
        for action in actions:
            child = sub.add_parser(action)
            child.add_argument("--device", required=True)
            if command == "proxy":
                child.add_argument("--service", required=True)
                child.add_argument("--allow-host-proxy", action="store_true")
                child.add_argument("--managed-session", help=argparse.SUPPRESS)
            if command == "trust":
                child.add_argument("--certificate" if action == "add" else "--fingerprint", required=True)
            if action in ("set", "restore"):
                child.add_argument("--address" if action == "set" else "--snapshot", required=action == "set")
    args = parser.parse_args()
    if args.action == "setup":
        if sys.platform != "darwin":
            print(json.dumps({"schema": setup_schema(args), "ok": False, "error": "Mimic setup requires macOS"}))
            return 1
        return setup(args)
    result = {"platform": "ios", "command": args.command, "action": args.action, "device": args.device}
    try:
        if sys.platform != "darwin":
            raise ValueError("Device network controls require macOS")
        device_id = str(uuid.UUID(args.device)).upper()
        state_home = Path(os.getenv("XDG_STATE_HOME") or Path.home() / ".local/state")
        locks = state_home / "wf/ios-device-network"
        locks.mkdir(mode=0o700, parents=True, exist_ok=True)
        with (locks / (device_id + ".lock")).open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            device = simulator(device_id)
            result.update(ok=True, result=trust(args, device) if args.command == "trust" else proxy(args))
    except (OSError, ValueError, sqlite3.Error, subprocess.SubprocessError) as error:
        print(json.dumps(dict(result, ok=False, error=str(error))))
        return 1
    print(json.dumps(result))
    return 0


if __name__ == "__main__":
    sys.exit(main())
