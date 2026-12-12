"""Install and run the restricted macOS simulator proxy helper."""
import fcntl
import ipaddress
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile

HELPER = Path("/Library/PrivilegedHelperTools/wf-mimic-ios-proxy.py")
SWIFT = HELPER.with_suffix(".swift")
STATE = Path("/private/var/db/wf-mimic-ios-proxy")
SUDOERS = Path("/private/etc/sudoers.d/wf-mimic-ios-proxy")
SESSION = re.compile(r"[a-f0-9]{64}")


def install_file(path, data, mode, check=None):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as file:
        temporary = Path(file.name)
        try:
            os.fchmod(file.fileno(), mode)
            file.write(data)
            file.flush()
            os.fsync(file.fileno())
            if check:
                result = subprocess.run([*check, temporary], capture_output=True, text=True, timeout=15)
                if result.returncode:
                    raise ValueError(result.stderr.strip() or result.stdout.strip() or "Invalid sudoers rule")
            temporary.replace(path)
        finally:
            temporary.unlink(missing_ok=True)
    fd = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def settings(service, snapshot=None):
    result = subprocess.run(
        ["/usr/bin/swift", SWIFT, service],
        input="" if snapshot is None else json.dumps(snapshot),
        capture_output=True, text=True, timeout=40, cwd="/",
        env={"PATH": "/usr/bin:/bin", "HOME": "/var/root"},
    )
    if result.returncode:
        raise ValueError(result.stderr.strip() or "macOS did not apply the proxy settings")
    return json.loads(result.stdout)


def handle(request, service, journal, configure=settings):
    requested_service = request.get("service") if isinstance(request, dict) else None
    if not isinstance(requested_service, str) or requested_service.casefold() != service.casefold():
        raise ValueError("This helper is configured for a different Mac network service")
    action = request.get("action")
    session = request.get("session")
    expected = {"action", "service", "session"}
    if action == "set":
        expected.add("address")
    if set(request) != expected or not isinstance(session, str) or not SESSION.fullmatch(session):
        raise ValueError("Invalid managed proxy request")
    point = json.loads(journal.read_text()) if journal.exists() else None
    if point and point["session"] != session:
        raise ValueError("Another managed session owns this Mac network service")
    if action == "get":
        return configure(service)
    if action == "restore":
        if point:
            proxy = configure(service, point["proxy"])
            journal.unlink()
            return {"restored": True, "proxy": proxy}
        return {"restored": False, "proxy": configure(service)}
    if action != "set" or point:
        raise ValueError("Restore the unfinished managed proxy session before setting it")
    address = request["address"]
    if not isinstance(address, str):
        raise ValueError("Invalid managed proxy address")
    host, _, port = address.rpartition(":")
    host = ipaddress.ip_address(host.strip("[]"))
    if not host.is_loopback or not re.fullmatch(r"[0-9]{1,5}", port) or not 1 <= int(port) <= 65535:
        raise ValueError("The managed proxy must listen on loopback with a valid port")
    previous = configure(service)
    install_file(journal, json.dumps({"session": session, "proxy": previous}).encode(), 0o600)
    proxy = {prefix + key: value for prefix in ("HTTP", "HTTPS")
             for key, value in (("Enable", 1), ("Proxy", str(host)), ("Port", int(port)))}
    return configure(service, proxy)


def main():
    if sys.platform != "darwin" or os.geteuid() != 0:
        raise ValueError("The managed proxy helper requires macOS administrator access")
    STATE.mkdir(mode=0o700, exist_ok=True)
    state = STATE.lstat()
    if not stat.S_ISDIR(state.st_mode) or state.st_uid != 0 or stat.S_IMODE(state.st_mode) != 0o700:
        raise ValueError("The managed proxy state directory must be private and root-owned")
    journal = STATE / "restore.json"
    with (STATE / "lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if sys.argv[1:2] == ["--install"] and len(sys.argv) in (5, 6):
            _, _, service, helper_source, swift_source, *transparent = sys.argv
            owner = os.environ.get("SUDO_USER", "")
            if not re.fullmatch(r"[a-zA-Z_][a-zA-Z0-9_-]*", owner) or owner == "root":
                raise ValueError("Run setup with sudo from the account that will use the helper")
            if not service.strip() or journal.exists():
                raise ValueError("Name a Mac network service and restore any unfinished session before setup")
            install_file(SWIFT, swift_source.encode(), 0o644)
            print(f"[mimic setup] Installed {SWIFT} as a root-owned file", file=sys.stderr, flush=True)
            settings(service)
            print(f"[mimic setup] Verified macOS network service {service!r}", file=sys.stderr, flush=True)
            install_file(HELPER, helper_source.encode(), 0o644)
            print(f"[mimic setup] Installed {HELPER} as a root-owned file", file=sys.stderr, flush=True)
            install_file(STATE / "service", service.encode(), 0o600)
            rule = f"{owner} ALL=(root) NOPASSWD: /usr/bin/python3 -I {HELPER}\n"
            install_file(SUDOERS, rule.encode(), 0o440, ("/usr/sbin/visudo", "-cf"))
            print(f"[mimic setup] Validated and installed {SUDOERS}", file=sys.stderr, flush=True)
            print(f"  {rule.rstrip()}", file=sys.stderr, flush=True)
            result = {"schema": "mimic-proxy-setup/1", "ok": True, "service": service}
            if transparent:
                try:
                    subprocess.run(
                        ["/usr/bin/python3", "-I", "-c", transparent[0], "--install", transparent[0]],
                        stdout=subprocess.DEVNULL, check=True, cwd="/", timeout=30,
                    )
                except (OSError, subprocess.SubprocessError) as error:
                    raise ValueError("The managed helper is installed. Transparent helper setup failed.") from error
                result.update(schema="mimic-setup/1", transparent=True, managed_proxy=True)
            print(json.dumps(result))
        elif len(sys.argv) == 1:
            raw = sys.stdin.buffer.read(4097)
            if len(raw) > 4096:
                raise ValueError("Managed proxy request is too large")
            print(json.dumps(handle(json.loads(raw), (STATE / "service").read_text(), journal)))
        else:
            raise ValueError("Invalid managed proxy helper invocation")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
